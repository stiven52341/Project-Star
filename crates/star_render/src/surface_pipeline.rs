//! GPU program that draws 3D meshes with their materials.

use std::num::NonZeroU64;

use star_core::{EngineError, EngineResult};
use star_math::{Mat4, Vec2, Vec3};
use wgpu::util::DeviceExt as _;

use crate::bytes::extend_with_f32s;
use crate::depth::DEPTH_FORMAT;
use crate::light::{LIGHTS_SIZE, encode_lights};
use crate::mesh_pipeline::slot_stride;
use crate::shadow::FrameShadows;
use crate::shadow_map::{
    MAP_ENTRIES, POINT_MAPS_BINDING, SAMPLER_BINDING, SPOT_MAPS_BINDING, SUN_MAP_BINDING,
    ShadowMaps,
};
use crate::shadow_pipeline::{ShadowParts, ShadowPipeline};
use crate::skinning::JointBuffer;
use crate::{AmbientLight, Color, Light, MAX_LIGHTS, MeshData, MeshVertex, VertexSkin};

/// 3D draws allowed per frame; bounds the size of the draw buffer.
const MAX_DRAWS_PER_FRAME: u32 = 4096;
/// Size of the `Draw` struct of `surface.wgsl`: two `mat4x4<f32>`, a
/// `mat3x3<f32>` (three padded columns) and three `vec4<f32>`.
const DRAW_SIZE: u32 = 224;
/// Position (3 floats), normal (3) and texture coordinates (2).
const FLOATS_PER_VERTEX: usize = 8;
const BYTES_PER_FLOAT: usize = 4;
const VERTEX_STRIDE: usize = FLOATS_PER_VERTEX * BYTES_PER_FLOAT;

const ATTRIBUTES: [wgpu::VertexAttribute; 3] =
    wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x2];
/// A skinned vertex's joints (4 whole numbers) and weights (4 decimals).
const SKIN_STRIDE: usize = 8 * BYTES_PER_FLOAT;
const SKIN_ATTRIBUTES: [wgpu::VertexAttribute; 2] =
    wgpu::vertex_attr_array![3 => Uint32x4, 4 => Float32x4];
const VERTICES: wgpu::VertexBufferLayout<'static> = wgpu::VertexBufferLayout {
    array_stride: VERTEX_STRIDE as wgpu::BufferAddress,
    step_mode: wgpu::VertexStepMode::Vertex,
    attributes: &ATTRIBUTES,
};
const SKIN: wgpu::VertexBufferLayout<'static> = wgpu::VertexBufferLayout {
    array_stride: SKIN_STRIDE as wgpu::BufferAddress,
    step_mode: wgpu::VertexStepMode::Vertex,
    attributes: &SKIN_ATTRIBUTES,
};
/// The vertex buffers of plain and of skinned meshes.
const PLAIN_BUFFERS: [Option<wgpu::VertexBufferLayout<'static>>; 1] = [Some(VERTICES)];
const SKINNED_BUFFERS: [Option<wgpu::VertexBufferLayout<'static>>; 2] =
    [Some(VERTICES), Some(SKIN)];
/// The bind groups of a skinned draw: its uniforms, the lights, the
/// texture and its joints.
const JOINTS_GROUP: u32 = 3;

/// The buffers of a 3D mesh, ready to be drawn.
pub(crate) struct GpuSurfaceMesh {
    vertex_buffer: wgpu::Buffer,
    index_buffer: wgpu::Buffer,
    index_count: u32,
    /// The joints and weights of each vertex, if a skeleton bends it.
    skin_buffer: Option<wgpu::Buffer>,
}

impl GpuSurfaceMesh {
    /// Uploads `mesh` to the GPU.
    pub(crate) fn upload(device: &wgpu::Device, mesh: &MeshData) -> EngineResult<Self> {
        let index_count =
            u32::try_from(mesh.indices().len()).map_err(|_| EngineError::CapacityExceeded {
                resource: "mesh indices",
            })?;
        let vertex_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("3D mesh vertices"),
            contents: &encode_vertices(mesh.vertices()),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let indices: Vec<u8> = mesh
            .indices()
            .iter()
            .flat_map(|index| index.to_le_bytes())
            .collect();
        let index_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("3D mesh indices"),
            contents: &indices,
            usage: wgpu::BufferUsages::INDEX,
        });
        let skin_buffer = mesh.skin().map(|skin| {
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("3D mesh joints"),
                contents: &encode_skin(skin),
                usage: wgpu::BufferUsages::VERTEX,
            })
        });
        Ok(Self {
            vertex_buffer,
            index_buffer,
            index_count,
            skin_buffer,
        })
    }
}

/// What the GPU needs to draw one 3D mesh.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct SurfaceUniforms {
    pub(crate) model_view_projection: Mat4,
    pub(crate) model: Mat4,
    /// Already in the target's color space.
    pub(crate) base_color: Color,
    pub(crate) metallic: f32,
    pub(crate) roughness: f32,
    /// How the texture is tiled and moved over the texture coordinates.
    pub(crate) tiling: Vec2,
    pub(crate) offset: Vec2,
}

/// The lights of a frame, as the GPU needs them.
pub(crate) struct FrameLights<'a> {
    pub(crate) camera_position: Vec3,
    pub(crate) ambient: AmbientLight,
    pub(crate) lights: &'a [Light],
    /// The shadows they cast.
    pub(crate) shadows: &'a FrameShadows,
}

/// Shader, GPU state and per-draw uniforms needed to draw 3D meshes.
///
/// As with colored meshes, every draw gets its own slot of one uniform
/// buffer, selected with a dynamic offset.
pub(crate) struct SurfacePipeline {
    pipeline: wgpu::RenderPipeline,
    /// The same, bending each vertex with the joints of its draw.
    skinned_pipeline: wgpu::RenderPipeline,
    joints: JointBuffer,
    draw_buffer: wgpu::Buffer,
    draw_bind_group: wgpu::BindGroup,
    draw_stride: u32,
    lights_layout: wgpu::BindGroupLayout,
    lights_buffer: wgpu::Buffer,
    /// The lights' uniforms and the shadow maps.
    lights_bind_group: wgpu::BindGroup,
    shadow_maps: ShadowMaps,
    shadow_pipeline: ShadowPipeline,
    /// Reused every frame so uploading draws and lights does not allocate.
    draw_staging: Vec<u8>,
    lights_staging: Vec<u8>,
}

impl SurfacePipeline {
    /// Prepares to draw into targets of `target_format`, with textures
    /// bound as `texture_layout` says.
    pub(crate) fn new(
        device: &wgpu::Device,
        target_format: wgpu::TextureFormat,
        texture_layout: &wgpu::BindGroupLayout,
    ) -> Self {
        let draw_stride = slot_stride(
            DRAW_SIZE,
            device.limits().min_uniform_buffer_offset_alignment,
        );
        let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("3D draws"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: true,
                    min_binding_size: NonZeroU64::new(u64::from(DRAW_SIZE)),
                },
                count: None,
            }],
        });
        let draw_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("3D draws"),
            size: u64::from(draw_stride) * u64::from(MAX_DRAWS_PER_FRAME),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let draw_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("3D draws"),
            layout: &bind_group_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                    buffer: &draw_buffer,
                    offset: 0,
                    size: NonZeroU64::new(u64::from(DRAW_SIZE)),
                }),
            }],
        });
        let (lights_layout, lights_buffer) = create_lights(device);
        let shadow_maps = ShadowMaps::new(device);
        let lights_bind_group = bind_lights(device, &lights_layout, &lights_buffer, &shadow_maps);
        let shader = device.create_shader_module(wgpu::include_wgsl!("shaders/surface.wgsl"));
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("3D pipeline layout"),
            bind_group_layouts: &[
                Some(&bind_group_layout),
                Some(&lights_layout),
                Some(texture_layout),
            ],
            immediate_size: 0,
        });
        let joints = JointBuffer::new(device);
        let shadow_pipeline = ShadowPipeline::new(
            device,
            &ShadowParts {
                shader: &shader,
                draw_layout: &bind_group_layout,
                joints_layout: joints.layout(),
                vertices: [&PLAIN_BUFFERS, &SKINNED_BUFFERS],
            },
        );
        let skinned_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("skinned 3D pipeline layout"),
            bind_group_layouts: &[
                Some(&bind_group_layout),
                Some(&lights_layout),
                Some(texture_layout),
                Some(joints.layout()),
            ],
            immediate_size: 0,
        });
        let parts = |layout, skinned| PipelineParts {
            shader: &shader,
            layout,
            target_format,
            skinned,
        };
        Self {
            pipeline: parts(&layout, false).create(device),
            skinned_pipeline: parts(&skinned_layout, true).create(device),
            joints,
            draw_buffer,
            draw_bind_group,
            draw_stride,
            lights_layout,
            lights_buffer,
            lights_bind_group,
            shadow_maps,
            shadow_pipeline,
            draw_staging: Vec::new(),
            lights_staging: Vec::new(),
        }
    }

    /// Copies the lights of this frame to the GPU, with their colors mapped
    /// by `to_target_space`.
    pub(crate) fn upload_lights(
        &mut self,
        queue: &wgpu::Queue,
        frame: &FrameLights<'_>,
        to_target_space: impl Fn(Color) -> Color,
    ) -> EngineResult<()> {
        if frame.lights.len() > MAX_LIGHTS {
            return Err(EngineError::CapacityExceeded {
                resource: "lights per frame",
            });
        }
        self.lights_staging.clear();
        encode_lights(
            &mut self.lights_staging,
            frame.camera_position,
            frame.ambient,
            frame.lights,
            frame.shadows,
            to_target_space,
        );
        queue.write_buffer(&self.lights_buffer, 0, &self.lights_staging);
        Ok(())
    }

    /// Makes the shadow maps the size `shadows` need, and copies the views
    /// from their lights to the GPU.
    pub(crate) fn prepare_shadows(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        shadows: &FrameShadows,
    ) {
        if self.shadow_maps.fit(device, shadows) {
            self.lights_bind_group = bind_lights(
                device,
                &self.lights_layout,
                &self.lights_buffer,
                &self.shadow_maps,
            );
        }
        self.shadow_pipeline.upload_views(queue, shadows);
    }

    /// The maps the shadows of this frame are drawn into.
    pub(crate) const fn shadow_maps(&self) -> &ShadowMaps {
        &self.shadow_maps
    }

    /// Draws the depth of `mesh` into a shadow map, seen from the light
    /// whose view is in slot `view`, with the uniforms uploaded in position
    /// `slot`, and bent by the joints of the skinned draw in position
    /// `joints`, if given.
    pub(crate) fn cast_shadow(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        (view, slot, joints): (u32, u32, Option<u32>),
        mesh: &GpuSurfaceMesh,
    ) {
        let skin = joints.zip(mesh.skin_buffer.as_ref());
        self.shadow_pipeline.bind(pass, skin.is_some(), view);
        pass.set_bind_group(0, &self.draw_bind_group, &[slot * self.draw_stride]);
        pass.set_vertex_buffer(0, mesh.vertex_buffer.slice(..));
        if let Some((joints, skin)) = skin {
            self.joints.bind(pass, JOINTS_GROUP, joints);
            pass.set_vertex_buffer(1, skin.slice(..));
        }
        pass.set_index_buffer(mesh.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
        pass.draw_indexed(0..mesh.index_count, 0, 0..1);
    }

    /// Copies the uniforms of every 3D draw of this frame to the GPU, in
    /// order.
    pub(crate) fn upload_draws(
        &mut self,
        queue: &wgpu::Queue,
        draws: impl ExactSizeIterator<Item = SurfaceUniforms>,
    ) -> EngineResult<()> {
        if draws.len() > MAX_DRAWS_PER_FRAME as usize {
            return Err(EngineError::CapacityExceeded {
                resource: "3D draws per frame",
            });
        }
        let padding = (self.draw_stride - DRAW_SIZE) as usize;
        self.draw_staging.clear();
        for draw in draws {
            encode_uniforms(&mut self.draw_staging, &draw);
            self.draw_staging
                .resize(self.draw_staging.len() + padding, 0);
        }
        if !self.draw_staging.is_empty() {
            queue.write_buffer(&self.draw_buffer, 0, &self.draw_staging);
        }
        Ok(())
    }

    /// Copies the joint matrices of every skinned draw of this frame to the
    /// GPU, in order.
    pub(crate) fn upload_joints<'a>(
        &mut self,
        queue: &wgpu::Queue,
        draws: impl Iterator<Item = &'a [Mat4]>,
    ) -> EngineResult<()> {
        self.joints.upload(queue, draws)
    }

    /// Draws `mesh` as [`SurfacePipeline::draw`], bent by the joints of the
    /// skinned draw in position `joints`; a mesh without joints is drawn
    /// as it is.
    pub(crate) fn draw_skinned(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        (slot, joints): (u32, u32),
        mesh: &GpuSurfaceMesh,
        texture: &wgpu::BindGroup,
    ) {
        let Some(skin) = &mesh.skin_buffer else {
            self.draw(pass, slot, mesh, texture);
            return;
        };
        pass.set_pipeline(&self.skinned_pipeline);
        self.bind_draw(pass, slot, texture);
        self.joints.bind(pass, JOINTS_GROUP, joints);
        pass.set_vertex_buffer(0, mesh.vertex_buffer.slice(..));
        pass.set_vertex_buffer(1, skin.slice(..));
        pass.set_index_buffer(mesh.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
        pass.draw_indexed(0..mesh.index_count, 0, 0..1);
    }

    fn bind_draw(&self, pass: &mut wgpu::RenderPass<'_>, slot: u32, texture: &wgpu::BindGroup) {
        pass.set_bind_group(0, &self.draw_bind_group, &[slot * self.draw_stride]);
        pass.set_bind_group(1, &self.lights_bind_group, &[]);
        pass.set_bind_group(2, texture, &[]);
    }

    /// Draws `mesh` with the uniforms uploaded in position `slot`, showing
    /// `texture`.
    pub(crate) fn draw(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        slot: u32,
        mesh: &GpuSurfaceMesh,
        texture: &wgpu::BindGroup,
    ) {
        pass.set_pipeline(&self.pipeline);
        self.bind_draw(pass, slot, texture);
        pass.set_vertex_buffer(0, mesh.vertex_buffer.slice(..));
        pass.set_index_buffer(mesh.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
        pass.draw_indexed(0..mesh.index_count, 0, 0..1);
    }
}

/// The layout and buffer of the lights of a frame, shared by every 3D
/// draw.
fn create_lights(device: &wgpu::Device) -> (wgpu::BindGroupLayout, wgpu::Buffer) {
    let [sun_entry, sampler_entry, spots_entry, points_entry] = MAP_ENTRIES;
    let lights_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("3D lights"),
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: NonZeroU64::new(LIGHTS_SIZE as u64),
                },
                count: None,
            },
            sun_entry,
            sampler_entry,
            spots_entry,
            points_entry,
        ],
    });
    let lights_buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("3D lights"),
        size: LIGHTS_SIZE as u64,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    (lights_layout, lights_buffer)
}

/// The lights' uniforms and the shadow maps, as the 3D draws read them.
fn bind_lights(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    buffer: &wgpu::Buffer,
    maps: &ShadowMaps,
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("3D lights"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: buffer.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: SUN_MAP_BINDING,
                resource: wgpu::BindingResource::TextureView(maps.sun.view()),
            },
            wgpu::BindGroupEntry {
                binding: SAMPLER_BINDING,
                resource: wgpu::BindingResource::Sampler(maps.sampler()),
            },
            wgpu::BindGroupEntry {
                binding: SPOT_MAPS_BINDING,
                resource: wgpu::BindingResource::TextureView(maps.spots.view()),
            },
            wgpu::BindGroupEntry {
                binding: POINT_MAPS_BINDING,
                resource: wgpu::BindingResource::TextureView(maps.points.view()),
            },
        ],
    })
}

fn encode_uniforms(bytes: &mut Vec<u8>, draw: &SurfaceUniforms) {
    extend_with_f32s(
        bytes,
        draw.model_view_projection.to_columns().as_flattened(),
    );
    extend_with_f32s(bytes, draw.model.to_columns().as_flattened());
    // Normals follow the inverse transpose, so non-uniform scales keep them
    // perpendicular to their surface; a flattened mesh has no inside to
    // light, and keeps the model's own.
    let normal_matrix = draw
        .model
        .inverse()
        .map_or(draw.model, Mat4::transposed)
        .to_columns();
    for column in &normal_matrix[..3] {
        extend_with_f32s(bytes, &[column[0], column[1], column[2], 0.0]);
    }
    let Color { r, g, b, a } = draw.base_color;
    extend_with_f32s(
        bytes,
        &[r, g, b, a, draw.metallic, draw.roughness, 0.0, 0.0],
    );
    extend_with_f32s(
        bytes,
        &[draw.tiling.x, draw.tiling.y, draw.offset.x, draw.offset.y],
    );
}

fn encode_vertices(vertices: &[MeshVertex]) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(vertices.len() * VERTEX_STRIDE);
    for vertex in vertices {
        let (Vec3 { x, y, z }, normal, Vec2 { x: u, y: v }) =
            (vertex.position, vertex.normal, vertex.uv);
        extend_with_f32s(&mut bytes, &[x, y, z, normal.x, normal.y, normal.z, u, v]);
    }
    bytes
}

fn encode_skin(skin: &[VertexSkin]) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(skin.len() * SKIN_STRIDE);
    for vertex in skin {
        bytes.extend(vertex.joints.iter().flat_map(|joint| joint.to_le_bytes()));
        extend_with_f32s(&mut bytes, &vertex.weights);
    }
    bytes
}

/// Everything that differs between the plain and the skinned pipelines.
struct PipelineParts<'a> {
    shader: &'a wgpu::ShaderModule,
    layout: &'a wgpu::PipelineLayout,
    target_format: wgpu::TextureFormat,
    skinned: bool,
}

impl PipelineParts<'_> {
    fn create(&self, device: &wgpu::Device) -> wgpu::RenderPipeline {
        let (entry_point, buffers): (_, &[_]) = if self.skinned {
            ("vs_skinned", &SKINNED_BUFFERS)
        } else {
            ("vs_main", &PLAIN_BUFFERS)
        };
        create_pipeline(device, self, entry_point, buffers)
    }
}

fn create_pipeline(
    device: &wgpu::Device,
    parts: &PipelineParts<'_>,
    entry_point: &str,
    buffers: &[Option<wgpu::VertexBufferLayout<'_>>],
) -> wgpu::RenderPipeline {
    let (shader, layout, target_format) = (parts.shader, parts.layout, parts.target_format);
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("3D pipeline"),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some(entry_point),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            buffers,
        },
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleList,
            front_face: wgpu::FrontFace::Ccw,
            // Closed meshes only show the faces that look at the camera.
            cull_mode: Some(wgpu::Face::Back),
            ..wgpu::PrimitiveState::default()
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: DEPTH_FORMAT,
            depth_write_enabled: Some(true),
            depth_compare: Some(wgpu::CompareFunction::Less),
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        }),
        multisample: wgpu::MultisampleState::default(),
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some("fs_main"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: target_format,
                blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_vertex_occupies_one_stride() {
        let mesh = MeshData::cube(Vec3::ONE).unwrap();

        assert_eq!(encode_vertices(mesh.vertices()).len(), 24 * VERTEX_STRIDE);
    }

    #[test]
    fn uniforms_fill_the_draw_struct() {
        let mut bytes = Vec::new();

        encode_uniforms(
            &mut bytes,
            &SurfaceUniforms {
                model_view_projection: Mat4::IDENTITY,
                model: Mat4::from_scale(Vec3::new(0.0, 1.0, 1.0)),
                base_color: Color::WHITE,
                metallic: 0.0,
                roughness: 0.5,
                tiling: Vec2::ONE,
                offset: Vec2::ZERO,
            },
        );

        assert_eq!(bytes.len(), DRAW_SIZE as usize);
    }
}
