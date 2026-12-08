//! GPU program that draws the depth of 3D meshes as a light sees them,
//! into its shadow map.

use std::num::NonZeroU64;

use star_math::Mat4;

use crate::MAX_SPOT_SHADOWS;
use crate::bytes::extend_with_f32s;
use crate::depth::DEPTH_FORMAT;
use crate::mesh_pipeline::slot_stride;
use crate::shadow::FrameShadows;

/// Pushes what casts a shadow a little away from the light, in steps of
/// the map's depth precision, so a lit surface does not shade itself
/// (“shadow acne”).
const CONSTANT_BIAS: i32 = 2;
/// The same, growing with how slanted the surface is to the light, where
/// one texel of the map spans more depth.
const SLOPE_BIAS: f32 = 2.0;

/// Where `surface.wgsl` reads the view from the light, in the lights'
/// group (which the shadow pipelines bind without the maps: a map cannot
/// be read while it is drawn into).
const CASTER_VIEW_BINDING: u32 = 4;
/// Size of one `mat4x4<f32>`.
const VIEW_SIZE: u32 = 64;
/// The slot of the sun's view; the spots' follow it, in the order of their
/// layers.
pub(crate) const SUN_VIEW: u32 = 0;
// `MAX_SPOT_SHADOWS` is a handful.
#[allow(clippy::cast_possible_truncation)]
const VIEW_SLOTS: u32 = 1 + MAX_SPOT_SHADOWS as u32;

/// The slot of the view of the spot whose shadow is in `layer`.
pub(crate) const fn spot_view(layer: u32) -> u32 {
    SUN_VIEW + 1 + layer
}

/// The pipelines that draw shadow casters, plain and skinned, and the
/// views from the lights that cast a shadow.
pub(crate) struct ShadowPipeline {
    plain: wgpu::RenderPipeline,
    skinned: wgpu::RenderPipeline,
    views: wgpu::Buffer,
    views_bind_group: wgpu::BindGroup,
    view_stride: u32,
    /// Reused every frame so uploading views does not allocate.
    staging: Vec<u8>,
}

/// What the shadow pipelines share with the 3D draws.
pub(crate) struct ShadowParts<'a> {
    /// `surface.wgsl`, whose `vs_shadow` entry points draw casters.
    pub(crate) shader: &'a wgpu::ShaderModule,
    pub(crate) draw_layout: &'a wgpu::BindGroupLayout,
    pub(crate) joints_layout: &'a wgpu::BindGroupLayout,
    /// The vertex buffers of plain and skinned meshes.
    pub(crate) vertices: [&'a [Option<wgpu::VertexBufferLayout<'a>>]; 2],
}

impl ShadowPipeline {
    pub(crate) fn new(device: &wgpu::Device, parts: &ShadowParts<'_>) -> Self {
        let view_stride = slot_stride(
            VIEW_SIZE,
            device.limits().min_uniform_buffer_offset_alignment,
        );
        let view_size = NonZeroU64::new(u64::from(VIEW_SIZE));
        let views_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("shadow views"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: CASTER_VIEW_BINDING,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: true,
                    min_binding_size: view_size,
                },
                count: None,
            }],
        });
        let views = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("shadow views"),
            size: u64::from(view_stride) * u64::from(VIEW_SLOTS),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let views_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("shadow views"),
            layout: &views_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: CASTER_VIEW_BINDING,
                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                    buffer: &views,
                    offset: 0,
                    size: view_size,
                }),
            }],
        });
        let skinned = create_pipeline(
            device,
            parts.shader,
            &[
                Some(parts.draw_layout),
                Some(&views_layout),
                None,
                Some(parts.joints_layout),
            ],
            ("vs_shadow_skinned", parts.vertices[1]),
        );
        let plain = create_pipeline(
            device,
            parts.shader,
            &[Some(parts.draw_layout), Some(&views_layout)],
            ("vs_shadow", parts.vertices[0]),
        );
        Self {
            plain,
            skinned,
            views,
            views_bind_group,
            view_stride,
            staging: Vec::new(),
        }
    }

    /// Copies the views from the lights that cast `shadows` to the GPU,
    /// each in its slot.
    pub(crate) fn upload_views(&mut self, queue: &wgpu::Queue, shadows: &FrameShadows) {
        let sun = shadows.sun.map(|sun| sun.view_projection);
        let spots = shadows.spots().map(|spot| Some(spot.view_projection));
        self.staging.clear();
        for view in std::iter::once(sun).chain(spots) {
            let matrix = view.unwrap_or(Mat4::IDENTITY);
            extend_with_f32s(&mut self.staging, matrix.to_columns().as_flattened());
            self.staging.resize(
                self.staging.len() + (self.view_stride - VIEW_SIZE) as usize,
                0,
            );
        }
        queue.write_buffer(&self.views, 0, &self.staging);
    }

    /// Sets the pipeline of a plain or `skinned` caster, seen from the light
    /// whose view is in slot `view`.
    pub(crate) fn bind(&self, pass: &mut wgpu::RenderPass<'_>, skinned: bool, view: u32) {
        pass.set_pipeline(if skinned { &self.skinned } else { &self.plain });
        pass.set_bind_group(1, &self.views_bind_group, &[view * self.view_stride]);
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
