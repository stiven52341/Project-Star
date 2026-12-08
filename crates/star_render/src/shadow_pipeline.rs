//! GPU program that draws the depth of 3D meshes as a light sees them,
//! into its shadow map.

use std::num::NonZeroU64;

use crate::depth::DEPTH_FORMAT;
use crate::light::LIGHTS_SIZE;

/// Pushes what casts a shadow a little away from the light, in steps of
/// the map's depth precision, so a lit surface does not shade itself
/// (“shadow acne”).
const CONSTANT_BIAS: i32 = 2;
/// The same, growing with how slanted the surface is to the light, where
/// one texel of the map spans more depth.
const SLOPE_BIAS: f32 = 2.0;

/// The pipelines that draw shadow casters, plain and skinned.
pub(crate) struct ShadowPipeline {
    plain: wgpu::RenderPipeline,
    skinned: wgpu::RenderPipeline,
    /// The lights' uniforms alone, which hold the view from the light: the
    /// map cannot be bound while it is drawn into.
    lights_bind_group: wgpu::BindGroup,
}

/// What the shadow pipelines share with the 3D draws.
pub(crate) struct ShadowParts<'a> {
    /// `surface.wgsl`, whose `vs_shadow` entry points draw casters.
    pub(crate) shader: &'a wgpu::ShaderModule,
    pub(crate) draw_layout: &'a wgpu::BindGroupLayout,
    pub(crate) joints_layout: &'a wgpu::BindGroupLayout,
    pub(crate) lights_buffer: &'a wgpu::Buffer,
    /// The vertex buffers of plain and skinned meshes.
    pub(crate) vertices: [&'a [Option<wgpu::VertexBufferLayout<'a>>]; 2],
}

impl ShadowPipeline {
    pub(crate) fn new(device: &wgpu::Device, parts: &ShadowParts<'_>) -> Self {
        let lights_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("shadow lights"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: NonZeroU64::new(LIGHTS_SIZE as u64),
                },
                count: None,
            }],
        });
        let lights_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("shadow lights"),
            layout: &lights_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: parts.lights_buffer.as_entire_binding(),
            }],
        });
        let skinned = create_pipeline(
            device,
            parts.shader,
            &[
                Some(parts.draw_layout),
                Some(&lights_layout),
                None,
                Some(parts.joints_layout),
            ],
            ("vs_shadow_skinned", parts.vertices[1]),
        );
        let plain = create_pipeline(
            device,
            parts.shader,
            &[Some(parts.draw_layout), Some(&lights_layout)],
            ("vs_shadow", parts.vertices[0]),
        );
        Self {
            plain,
            skinned,
            lights_bind_group,
        }
    }

    /// Sets the pipeline of a plain or `skinned` caster, with the view from
    /// the light.
    pub(crate) fn bind(&self, pass: &mut wgpu::RenderPass<'_>, skinned: bool) {
        pass.set_pipeline(if skinned { &self.skinned } else { &self.plain });
        pass.set_bind_group(1, &self.lights_bind_group, &[]);
    }
}

fn create_pipeline(
    device: &wgpu::Device,
    shader: &wgpu::ShaderModule,
    groups: &[Option<&wgpu::BindGroupLayout>],
    (entry_point, buffers): (&str, &[Option<wgpu::VertexBufferLayout<'_>>]),
) -> wgpu::RenderPipeline {
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("shadow pipeline layout"),
        bind_group_layouts: groups,
        immediate_size: 0,
    });
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("shadow pipeline"),
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some(entry_point),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            buffers,
        },
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleList,
            front_face: wgpu::FrontFace::Ccw,
            // Both faces cast: a thin wall or a leaf has only one.
            cull_mode: None,
            ..wgpu::PrimitiveState::default()
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: DEPTH_FORMAT,
            depth_write_enabled: Some(true),
            depth_compare: Some(wgpu::CompareFunction::Less),
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState {
                constant: CONSTANT_BIAS,
                slope_scale: SLOPE_BIAS,
                clamp: 0.0,
            },
        }),
        multisample: wgpu::MultisampleState::default(),
        // Only the depth is drawn.
        fragment: None,
        multiview_mask: None,
        cache: None,
    })
}
