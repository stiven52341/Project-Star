//! Draws frames into any color target: a window surface or an offscreen texture.

use star_core::{BlockFormat, CompressedImage, EngineError, EngineResult};
use wgpu::util::DeviceExt as _;

use crate::compressed_texture::{readable_formats, reads};
use crate::depth::{DepthBuffer, FARTHEST_DEPTH};
use crate::mesh::{GpuMesh, Topology, primitive_vertex_count};
use crate::mesh_pipeline::MeshPipeline;
use crate::screen_fit::{FitMode, ScreenArea, ScreenFit};
use crate::shadow::{CUBE_FACES, FrameShadows, ShadowResolution};
use crate::shadow_map::begin_shadow_pass;
use crate::shadow_pipeline::{SUN_VIEW, point_view, spot_view};
use crate::sprite_pipeline::{SpriteLights, SpritePipeline};
use crate::store::Store;
use crate::surface_pipeline::{FrameLights, GpuSurfaceMesh, SurfacePipeline, SurfaceUniforms};
use crate::texture::{GpuTexture, TextureBindings};
use crate::vertex::encode_vertices;
use star_math::{Mat4, Vec2};

use crate::{
    AmbientLight, Color, Frame, Image, Mesh3dId, MeshData, MeshId, Sprite, TextureFilter,
    TextureId, TextureOptions, Vertex,
};

/// GPU resources shared by every render target: device, pipelines, meshes
/// and textures.
pub(crate) struct SceneRenderer {
    device: wgpu::Device,
    queue: wgpu::Queue,
    target_format: wgpu::TextureFormat,
    depth_buffer: DepthBuffer,
    mesh_pipeline: MeshPipeline,
    surface_pipeline: SurfacePipeline,
    sprite_pipeline: SpritePipeline,
    /// The sprites over everything, with their own camera.
    overlay_pipeline: SpritePipeline,
    /// The overlays of the frame being drawn, placed for their camera.
    overlay_staging: Vec<Sprite>,
    /// The size of the targets, in pixels, which overlays are placed in.
    size: (u32, u32),
    texture_bindings: TextureBindings,
    meshes: Store<GpuMesh>,
    surface_meshes: Store<GpuSurfaceMesh>,
    textures: Store<GpuTexture>,
    /// What 3D materials without a texture show: one white pixel.
    white_texture: GpuTexture,
    /// How many texels wide shadow maps are at most: what the GPU can
    /// hold, or less if the game says so.
    max_shadow_texels: u32,
    /// How frames' cameras adapt to targets of another shape than the
    /// game's.
    screen_fit: ScreenFit,
    /// A white pixel, tinted black for the bars around the game's view;
    /// made once the fit needs bars.
    bar_texture: Option<TextureId>,
}

impl SceneRenderer {
    /// Prepares to draw into `width` x `height` targets of `target_format`.
    pub(crate) fn new(
        device: wgpu::Device,
        queue: wgpu::Queue,
        target_format: wgpu::TextureFormat,
        width: u32,
        height: u32,
    ) -> Self {
        let mut texture_bindings = TextureBindings::new(&device, target_format);
        let white_texture = texture_bindings.upload_white(&device, &queue);
        Self {
            depth_buffer: DepthBuffer::new(&device, width, height),
            mesh_pipeline: MeshPipeline::new(&device, target_format),
            surface_pipeline: SurfacePipeline::new(
                &device,
                target_format,
                texture_bindings.layout(),
            ),
            white_texture,
            sprite_pipeline: SpritePipeline::new(&device, target_format, texture_bindings.layout()),
            overlay_pipeline: SpritePipeline::new(
                &device,
                target_format,
                texture_bindings.layout(),
            ),
            overlay_staging: Vec::new(),
            size: (width, height),
            texture_bindings,
            meshes: Store::default(),
            surface_meshes: Store::default(),
            textures: Store::default(),
            max_shadow_texels: device.limits().max_texture_dimension_2d,
            screen_fit: ScreenFit::default(),
            bar_texture: None,
            device,
            queue,
            target_format,
        }
    }

    pub(crate) fn device(&self) -> &wgpu::Device {
        &self.device
    }

    pub(crate) fn queue(&self) -> &wgpu::Queue {
        &self.queue
    }

    /// Makes shadow maps no sharper than `resolution`, nor than the GPU
    /// can hold.
    pub(crate) fn limit_shadows(&mut self, resolution: ShadowResolution) {
        self.max_shadow_texels = self
            .device
            .limits()
            .max_texture_dimension_2d
            .min(resolution.texels());
    }

    /// Adapts frames' cameras to targets of another shape as `fit` says.
    ///
    /// # Errors
    ///
    /// Returns the error making the texture of the bars, if `fit` has them.
    pub(crate) fn fit_screen(&mut self, fit: ScreenFit) -> EngineResult<()> {
        self.screen_fit = fit;
        if fit.mode == FitMode::Bars && self.bar_texture.is_none() {
            let white = Image::from_rgba8(1, 1, vec![u8::MAX; 4])?;
            self.bar_texture = Some(self.create_texture(&white, TextureFilter::Pixelated)?);
        }
        Ok(())
    }

    /// How many texels wide shadow maps are at most.
    #[cfg(test)]
    pub(crate) const fn max_shadow_texels(&self) -> u32 {
        self.max_shadow_texels
    }

    /// Matches the depth buffer to a new target size.
    pub(crate) fn resize(&mut self, width: u32, height: u32) {
        self.depth_buffer = DepthBuffer::new(&self.device, width, height);
        self.size = (width, height);
    }

    /// Uploads `vertices`, grouped as `topology`, to the GPU.
    pub(crate) fn create_mesh(
        &mut self,
        vertices: &[Vertex],
        topology: Topology,
    ) -> EngineResult<MeshId> {
        let vertex_count = primitive_vertex_count(vertices.len(), topology)?;
        let contents = encode_vertices(vertices, |color| self.to_target_space(color));
        let vertex_buffer = self
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("mesh vertices"),
                contents: &contents,
                usage: wgpu::BufferUsages::VERTEX,
            });
        Ok(MeshId(self.meshes.insert(GpuMesh {
            vertex_buffer,
            vertex_count,
            topology,
        })))
    }

    /// Uploads the 3D `mesh` to the GPU.
    pub(crate) fn create_mesh_3d(&mut self, mesh: &MeshData) -> EngineResult<Mesh3dId> {
        let uploaded = GpuSurfaceMesh::upload(&self.device, mesh)?;
        Ok(Mesh3dId(self.surface_meshes.insert(uploaded)))
    }

    /// Uploads `image` to the GPU, to be drawn with `filter`.
    pub(crate) fn create_texture(
        &mut self,
        image: &Image,
        options: impl Into<TextureOptions>,
    ) -> EngineResult<TextureId> {
        let texture =
            self.texture_bindings
                .upload(&self.device, &self.queue, image, options.into())?;
        Ok(TextureId(self.textures.insert(texture)))
    }

    /// The compressed formats this GPU reads.
    pub(crate) fn compressed_formats(&self) -> Vec<BlockFormat> {
        readable_formats(self.device.features())
    }

    /// Whether this GPU reads textures compressed in `format`.
    pub(crate) fn reads_compressed(&self, format: BlockFormat) -> bool {
        reads(self.device.features(), format)
    }

    /// Uploads the blocks of `image`, to be drawn as `options` say.
    pub(crate) fn create_compressed_texture(
        &mut self,
        image: &CompressedImage,
        options: impl Into<TextureOptions>,
    ) -> EngineResult<TextureId> {
        let texture = self.texture_bindings.upload_compressed(
            &self.device,
            &self.queue,
            image,
            options.into(),
        )?;
        Ok(TextureId(self.textures.insert(texture)))
    }

    /// Changes the texture `id` to the blocks of `image`.
    pub(crate) fn replace_compressed_texture(
        &mut self,
        id: TextureId,
        image: &CompressedImage,
        options: impl Into<TextureOptions>,
    ) -> EngineResult<()> {
        self.texture(id)?;
        let texture = self.texture_bindings.upload_compressed(
            &self.device,
            &self.queue,
            image,
            options.into(),
        )?;
        self.textures.replace(id.0, texture);
        Ok(())
    }

    /// Changes the image of the texture `id`, which keeps being drawn by the
    /// sprites that use it.
    pub(crate) fn replace_texture(
        &mut self,
        id: TextureId,
        image: &Image,
        options: impl Into<TextureOptions>,
    ) -> EngineResult<()> {
        self.texture(id)?;
        let texture =
            self.texture_bindings
                .upload(&self.device, &self.queue, image, options.into())?;
        self.textures.replace(id.0, texture);
        Ok(())
    }

    /// Draws `frame` into `target`, `size` pixels wide and tall, and
    /// submits the work to the GPU.
    pub(crate) fn render(
        &mut self,
        target: &wgpu::TextureView,
        size: (u32, u32),
        frame: &Frame,
    ) -> EngineResult<()> {
        self.render_with_depth(target, None, size, frame)
    }

    /// As [`SceneRenderer::render`], with `depth` (of `target`'s size and
    /// [`DEPTH_FORMAT`](crate::depth::DEPTH_FORMAT)) as the depth buffer
    /// instead of the renderer's own, if given: to draw into targets of
    /// other sizes.
    pub(crate) fn render_with_depth(
        &mut self,
        target: &wgpu::TextureView,
        depth: Option<&wgpu::TextureView>,
        size: (u32, u32),
        frame: &Frame,
    ) -> EngineResult<()> {
        let (width, height) = pixels(size);
        let area = self.screen_fit.shown_area(width, height);
        let aspect_ratio = area.aspect_ratio().unwrap_or(1.0);
        let camera = frame.camera().fitted(self.screen_fit, aspect_ratio);
        let view_projection = camera.view_projection(aspect_ratio).ok_or_else(|| {
            EngineError::Rendering(
                "the camera needs distinct position and target, and must not look straight up or down"
                    .to_owned(),
            )
        })?;
        self.mesh_pipeline.upload_transforms(
            &self.queue,
            frame
                .draws()
                .iter()
                .map(|draw| view_projection * draw.transform),
        )?;
        let target_format = self.target_format;
        self.surface_pipeline.upload_draws(
            &self.queue,
            frame.surfaces().iter().map(|draw| SurfaceUniforms {
                model_view_projection: view_projection * draw.transform,
                model: draw.transform,
                base_color: draw.material.base_color.in_target_space(target_format),
                metallic: draw.material.metallic,
                roughness: draw.material.roughness,
                tiling: draw.material.tiling,
                offset: draw.material.offset,
            }),
        )?;
        self.surface_pipeline.upload_joints(
            &self.queue,
            frame
                .surfaces()
                .iter()
                .filter_map(|draw| frame.joints_of(draw)),
        )?;
        let shadows = FrameShadows::of(
            frame.lights(),
            &camera,
            aspect_ratio,
            self.max_shadow_texels,
        );
        self.surface_pipeline
            .prepare_shadows(&self.device, &self.queue, &shadows);
        self.surface_pipeline.upload_lights(
            &self.queue,
            &FrameLights {
                camera_position: camera.lighting_position(),
                ambient: frame.ambient_light(),
                lights: frame.lights(),
                shadows: &shadows,
            },
            |color| color.in_target_space(target_format),
        )?;
        self.sprite_pipeline.prepare(
            &self.device,
            &self.queue,
            view_projection,
            frame.sprites(),
            &SpriteLights {
                ambient: frame.ambient_light_2d(),
                lights: frame.lights_2d(),
            },
            |color| color.in_target_space(target_format),
        )?;
        self.prepare_overlays(frame, target_format, (width, height), area)?;
        let depth = depth.unwrap_or(self.depth_buffer.view());
        let commands = self.encode(target, depth, frame, &shadows, area)?;
        self.queue.submit([commands]);
        Ok(())
    }

    /// Copies the overlays of `frame` to the GPU, under them the bars
    /// around `area` (the part of the target the game is shown in) if the
    /// fit has them, seen by a camera of the target's pixels (`size`), Y
    /// up from its top-left corner: their Y, downwards, is turned around.
    fn prepare_overlays(
        &mut self,
        frame: &Frame,
        target_format: wgpu::TextureFormat,
        (width, height): (f32, f32),
        area: ScreenArea,
    ) -> EngineResult<()> {
        self.overlay_staging.clear();
        if let Some(texture) = self.bar_texture
            && self.screen_fit.mode == FitMode::Bars
        {
            self.overlay_staging
                .extend(bars_around(area, (width, height), texture));
        }
        self.overlay_staging
            .extend(frame.overlays().iter().map(|sprite| Sprite {
                position: Vec2::new(sprite.position.x, -sprite.position.y),
                ..*sprite
            }));
        let pixels = Mat4::orthographic(0.0, width, -height, 0.0, OVERLAY_NEAR, OVERLAY_FAR);
        self.overlay_pipeline.prepare(
            &self.device,
            &self.queue,
            pixels,
            &self.overlay_staging,
            &SpriteLights {
                ambient: AmbientLight::FULL,
                lights: &[],
            },
            |color| color.in_target_space(target_format),
        )
    }

    /// sRGB render targets expect linear colors; the GPU re-encodes them.
    pub(crate) fn to_target_space(&self, color: Color) -> Color {
        color.in_target_space(self.target_format)
    }

    fn encode(
        &self,
        target: &wgpu::TextureView,
        depth: &wgpu::TextureView,
        frame: &Frame,
        shadows: &FrameShadows,
        area: ScreenArea,
    ) -> EngineResult<wgpu::CommandBuffer> {
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("frame encoder"),
            });
        self.encode_shadows(&mut encoder, frame, shadows)?;
        {
            let mut pass = self.begin_main_pass(&mut encoder, target, depth, frame.clear_color());
            pass.set_viewport(area.x, area.y, area.width, area.height, 0.0, 1.0);
            let mut skinned = 0;
            for (slot, draw) in (0..).zip(frame.surfaces()) {
                let mesh = self.mesh_3d(draw.mesh)?;
                let texture = match draw.material.base_color_texture {
                    Some(id) => self.texture(id)?,
                    None => &self.white_texture,
                };
                if frame.joints_of(draw).is_some() {
                    self.surface_pipeline.draw_skinned(
                        &mut pass,
                        (slot, skinned),
                        mesh,
                        &texture.bind_group,
                    );
                    skinned += 1;
                } else {
                    self.surface_pipeline
                        .draw(&mut pass, slot, mesh, &texture.bind_group);
                }
            }
            for (slot, draw) in (0..).zip(frame.draws()) {
                let mesh = self.mesh(draw.mesh)?;
                self.mesh_pipeline.draw(&mut pass, slot, mesh);
            }
            self.sprite_pipeline.draw(&mut pass, |id| {
                self.texture(id).map(|texture| &texture.bind_group)
            })?;
        }
        if !self.overlay_staging.is_empty() {
            let mut pass = begin_overlay_pass(&mut encoder, target, depth);
            self.overlay_pipeline.draw(&mut pass, |id| {
                self.texture(id).map(|texture| &texture.bind_group)
            })?;
        }
        Ok(encoder.finish())
    }

    /// Draws every 3D mesh of `frame` into the shadow maps of the lights
    /// that cast `shadows`, one pass each.
    fn encode_shadows(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        frame: &Frame,
        shadows: &FrameShadows,
    ) -> EngineResult<()> {
        let maps = self.surface_pipeline.shadow_maps();
        let sun = shadows
            .sun
            .and_then(|_| maps.sun.layer(0))
            .map(|layer| (SUN_VIEW, layer));
        let spots = (0..shadows.spots().count())
            .filter_map(|layer| Some((spot_view(layer), maps.spots.layer(layer)?)));
        let faces = (0..shadows.points().count() * CUBE_FACES)
            .filter_map(|layer| Some((point_view(layer), maps.points.layer(layer)?)));
        for (view, layer) in sun.into_iter().chain(spots).chain(faces) {
            self.encode_casters(&mut begin_shadow_pass(encoder, layer), frame, view)?;
        }
        Ok(())
    }

    /// Draws every 3D mesh of `frame` into a shadow map, seen from the
    /// light whose view is in slot `view`.
    fn encode_casters(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        frame: &Frame,
        view: u32,
    ) -> EngineResult<()> {
        let mut skinned = 0;
        for (slot, draw) in (0..).zip(frame.surfaces()) {
            let mesh = self.mesh_3d(draw.mesh)?;
            let joints = frame.joints_of(draw).map(|_| {
                skinned += 1;
                skinned - 1
            });
            self.surface_pipeline
                .cast_shadow(pass, (view, slot, joints), mesh);
        }
        Ok(())
    }

    fn mesh(&self, id: MeshId) -> EngineResult<&GpuMesh> {
        self.meshes
            .get(id.0)
            .ok_or_else(|| EngineError::Rendering(format!("unknown mesh {id:?}")))
    }

    fn mesh_3d(&self, id: Mesh3dId) -> EngineResult<&GpuSurfaceMesh> {
        self.surface_meshes
            .get(id.0)
            .ok_or_else(|| EngineError::Rendering(format!("unknown 3D mesh {id:?}")))
    }

    /// Width and height in pixels of the texture `id`, if it is one of
    /// this renderer.
    pub(crate) fn texture_size(&self, id: TextureId) -> Option<[u32; 2]> {
        self.textures.get(id.0).map(|texture| texture.size)
    }

    fn texture(&self, id: TextureId) -> EngineResult<&GpuTexture> {
        self.textures
            .get(id.0)
            .ok_or_else(|| EngineError::Rendering(format!("unknown texture {id:?}")))
    }

    fn begin_main_pass<'encoder>(
        &self,
        encoder: &'encoder mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        depth: &wgpu::TextureView,
        clear_color: Color,
    ) -> wgpu::RenderPass<'encoder> {
        encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("main pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(self.to_target_space(clear_color).to_wgpu()),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: depth,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(FARTHEST_DEPTH),
                    store: wgpu::StoreOp::Discard,
                }),
                stencil_ops: None,
            }),
            ..Default::default()
        })
    }
}

/// The depth overlays are seen between: they lie at depth 0.
/// The layer of the bars around the game's view: under every overlay.
const BAR_LAYER: i32 = i32::MIN;

/// A target's size in pixels, as the GPU's coordinates take it.
// Target sizes are far below where `f32` skips whole pixels.
#[allow(clippy::cast_precision_loss)]
const fn pixels((width, height): (u32, u32)) -> (f32, f32) {
    (width as f32, height as f32)
}

/// The black rectangles of a target `width` by `height` around `area`, as
/// overlays of the white pixel `texture` (Y up, from the top-left corner):
/// at the sides, or above and below. None where `area` reaches the edge.
fn bars_around(
    area: ScreenArea,
    (width, height): (f32, f32),
    texture: TextureId,
) -> impl Iterator<Item = Sprite> {
    let right = area.x + area.width;
    let bottom = area.y + area.height;
    [
        (0.0, 0.0, area.x, height),
        (right, 0.0, width - right, height),
        (0.0, 0.0, width, area.y),
        (0.0, bottom, width, height - bottom),
    ]
    .into_iter()
    .filter(|&(_, _, bar_width, bar_height)| bar_width > 0.0 && bar_height > 0.0)
    .map(move |(x, y, bar_width, bar_height)| Sprite {
        anchor: TOP_LEFT,
        color: Color::BLACK,
        layer: BAR_LAYER,
        ..Sprite::new(texture, Vec2::new(x, -y), Vec2::new(bar_width, bar_height))
    })
}

/// An overlay's top-left corner, where bars are placed from.
const TOP_LEFT: Vec2 = Vec2::new(0.0, 1.0);

const OVERLAY_NEAR: f32 = -1.0;
const OVERLAY_FAR: f32 = 1.0;

/// A pass over what the main pass drew, keeping its colors, with a depth
/// of its own so nothing of the scene hides the overlays.
fn begin_overlay_pass<'encoder>(
    encoder: &'encoder mut wgpu::CommandEncoder,
    target: &wgpu::TextureView,
    depth: &wgpu::TextureView,
) -> wgpu::RenderPass<'encoder> {
    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("overlay pass"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: target,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Load,
                store: wgpu::StoreOp::Store,
            },
        })],
        depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
            view: depth,
            depth_ops: Some(wgpu::Operations {
                load: wgpu::LoadOp::Clear(FARTHEST_DEPTH),
                store: wgpu::StoreOp::Discard,
            }),
            stencil_ops: None,
        }),
        ..Default::default()
    })
}
