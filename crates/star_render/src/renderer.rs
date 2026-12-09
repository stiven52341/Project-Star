//! GPU renderer bound to a window.

use star_core::{EngineError, EngineResult};
use star_platform::{Window, WindowSize};

use crate::compressed_texture::compression_features;
use crate::mesh::Topology;
use crate::scene_renderer::SceneRenderer;
use crate::{
    BlockFormat, CompressedImage, Frame, GpuInfo, GraphicsBackend, Image, Mesh3dId, MeshData,
    MeshId, ScreenFit, ShadowResolution, TextureId, TextureOptions, Vertex,
};

/// Settings that control how the renderer is created.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RendererConfig {
    /// Native graphics API to use.
    pub backend: GraphicsBackend,
    /// Synchronize frames with the display refresh rate to avoid tearing.
    pub vsync: bool,
    /// The sharpest shadows any light casts: lights that ask for sharper
    /// ones get these, so weaker devices can be spared their cost.
    pub max_shadow_resolution: ShadowResolution,
    /// How the game's view adapts to screens of another shape than the
    /// one it was made for.
    pub screen_fit: ScreenFit,
}

impl Default for RendererConfig {
    fn default() -> Self {
        Self {
            backend: GraphicsBackend::Auto,
            vsync: true,
            max_shadow_resolution: ShadowResolution::Ultra,
            screen_fit: ScreenFit::default(),
        }
    }
}

/// Draws frames into a window using the GPU.
pub struct Renderer {
    window: Window,
    instance: wgpu::Instance,
    /// `None` while the system took the window's surface away (an Android
    /// app in the background).
    surface: Option<wgpu::Surface<'static>>,
    surface_config: wgpu::SurfaceConfiguration,
    gpu_info: GpuInfo,
    scene: SceneRenderer,
}

impl Renderer {
    /// Connects to the GPU and prepares `window` for drawing.
    ///
    /// # Errors
    ///
    /// Returns [`EngineError::UnsupportedPlatform`] if the requested backend
    /// does not exist on this platform, and [`EngineError::Initialization`] if
    /// no GPU supports it or the window cannot be drawn into.
    pub fn new(window: &Window, config: RendererConfig) -> EngineResult<Self> {
        ensure_backend_is_available(config.backend)?;
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends: config.backend.to_wgpu(),
            ..wgpu::InstanceDescriptor::new_with_display_handle(Box::new(window.clone()))
        });
        let surface = create_surface(&instance, window)?;
        let adapter = request_adapter(&instance, &surface, config.backend)?;
        let (device, queue) = request_device(&adapter)?;
        let surface_config =
            surface_configuration(&surface, &adapter, window.size(), config.vsync)?;
        let mut scene = SceneRenderer::new(
            device,
            queue,
            surface_config.format,
            surface_config.width,
            surface_config.height,
        );
        scene.limit_shadows(config.max_shadow_resolution);
        scene.fit_screen(config.screen_fit)?;

        let renderer = Self {
            window: window.clone(),
            instance,
            surface: Some(surface),
            surface_config,
            gpu_info: GpuInfo::from_wgpu(&adapter.get_info()),
            scene,
        };
        renderer.configure_surface();
        Ok(renderer)
    }

    /// GPU and graphics API in use.
    #[must_use]
    pub fn gpu_info(&self) -> &GpuInfo {
        &self.gpu_info
    }

    /// Uploads a triangle list to the GPU: every 3 vertices form a triangle.
    ///
    /// # Errors
    ///
    /// Returns [`EngineError::Rendering`] if `vertices` is empty or not a
    /// multiple of 3.
    pub fn create_mesh(&mut self, vertices: &[Vertex]) -> EngineResult<MeshId> {
        self.scene.create_mesh(vertices, Topology::Triangles)
    }

    /// Uploads line segments to the GPU: every 2 vertices form a segment.
    ///
    /// # Errors
    ///
    /// Returns [`EngineError::Rendering`] if `vertices` is empty or odd.
    pub fn create_lines(&mut self, vertices: &[Vertex]) -> EngineResult<MeshId> {
        self.scene.create_mesh(vertices, Topology::Lines)
    }

    /// Uploads a 3D mesh to the GPU, to be drawn with
    /// [`Frame::draw_mesh_3d`](crate::Frame::draw_mesh_3d).
    ///
    /// # Errors
    ///
    /// Returns [`EngineError::CapacityExceeded`](star_core::EngineError::CapacityExceeded)
    /// if the mesh has more indices than the GPU can count.
    pub fn create_mesh_3d(&mut self, mesh: &MeshData) -> EngineResult<Mesh3dId> {
        self.scene.create_mesh_3d(mesh)
    }

    /// Uploads `image` to the GPU, made and read as `options` say: a
    /// [`TextureFilter`](crate::TextureFilter) alone gives a texture as
    /// sprites take it.
    ///
    /// # Errors
    ///
    /// Returns [`EngineError::Rendering`](star_core::EngineError::Rendering)
    /// if the GPU does not support textures that big.
    pub fn create_texture(
        &mut self,
        image: &Image,
        options: impl Into<TextureOptions>,
    ) -> EngineResult<TextureId> {
        self.scene.create_texture(image, options)
    }

    /// Changes the image of the texture `id`, e.g. after its file changed;
    /// the sprites that use it show the new image from the next frame on.
    ///
    /// # Errors
    ///
    /// Returns [`EngineError::Rendering`](star_core::EngineError::Rendering)
    /// if `id` is not a texture of this renderer or the GPU does not support
    /// textures that big.
    pub fn replace_texture(
        &mut self,
        id: TextureId,
        image: &Image,
        options: impl Into<TextureOptions>,
    ) -> EngineResult<()> {
        self.scene.replace_texture(id, image, options)
    }

    /// The formats of compressed textures this GPU reads (none on some):
    /// textures in another format must be given as plain images.
    #[must_use]
    pub fn compressed_formats(&self) -> Vec<BlockFormat> {
        self.scene.compressed_formats()
    }

    /// Whether this GPU reads textures compressed in `format`.
    #[must_use]
    pub fn reads_compressed(&self, format: BlockFormat) -> bool {
        self.scene.reads_compressed(format)
    }

    /// Uploads a texture already compressed for the GPU, read as `options`
    /// say (with its mipmaps only if they ask for them; its largest side
    /// was chosen when it was compressed).
    ///
    /// # Errors
    ///
    /// Returns [`EngineError::Rendering`](star_core::EngineError::Rendering)
    /// if this GPU does not read its format (see
    /// [`Self::reads_compressed`]), its sides are not multiples of 4
    /// pixels, or it is too big for the GPU.
    pub fn create_compressed_texture(
        &mut self,
        image: &CompressedImage,
        options: impl Into<TextureOptions>,
    ) -> EngineResult<TextureId> {
        self.scene.create_compressed_texture(image, options)
    }

    /// Changes the texture `id` to a texture already compressed for the
    /// GPU, e.g. after its file changed.
    ///
    /// # Errors
    ///
    /// As [`Self::create_compressed_texture`], or if `id` is not a texture
    /// of this renderer.
    pub fn replace_compressed_texture(
        &mut self,
        id: TextureId,
        image: &CompressedImage,
        options: impl Into<TextureOptions>,
    ) -> EngineResult<()> {
        self.scene.replace_compressed_texture(id, image, options)
    }

    /// Width and height in pixels of the texture `id`, if it is one of
    /// this renderer: what [`PixelRegion`](crate::PixelRegion)s are cut
    /// from.
    #[must_use]
    pub fn texture_size(&self, id: TextureId) -> Option<[u32; 2]> {
        self.scene.texture_size(id)
    }

    /// Adapts the render target to a new window size.
    pub fn resize(&mut self, size: WindowSize) {
        if size.is_empty() {
            return;
        }
        self.surface_config.width = size.width;
        self.surface_config.height = size.height;
        self.configure_surface();
        self.scene.resize(size.width, size.height);
    }

    /// Lets go of the window's surface, which the system is taking away
    /// (an Android app going to the background). Frames are skipped until
    /// [`Renderer::resume`].
    pub fn suspend(&mut self) {
        self.surface = None;
    }

    /// Draws into the window again after [`Renderer::suspend`], with a new
    /// surface of its current size. Textures and meshes are kept.
    ///
    /// # Errors
    ///
    /// Returns [`EngineError::Initialization`] if the window cannot be drawn
    /// into.
    pub fn resume(&mut self) -> EngineResult<()> {
        let size = self.window.size();
        if !size.is_empty() {
            self.surface_config.width = size.width;
            self.surface_config.height = size.height;
            self.scene.resize(size.width, size.height);
        }
        self.recreate_surface()
    }

    /// Draws `frame` and shows it on screen.
    ///
    /// Frames that cannot be drawn right now (minimized window, outdated
    /// surface, suspended renderer) are skipped silently.
    ///
    /// # Errors
    ///
    /// Returns [`EngineError::Rendering`] if the camera has no valid
    /// orientation, a mesh is unknown or the GPU reports an unrecoverable
    /// error, and [`EngineError::CapacityExceeded`] if the frame has too many draws.
    pub fn render(&mut self, frame: &Frame) -> EngineResult<()> {
        let size = self.window.size();
        if size.is_empty() {
            return Ok(());
        }
        let Some(surface_texture) = self.acquire_frame()? else {
            return Ok(());
        };
        let view = surface_texture
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        self.scene.render(&view, (size.width, size.height), frame)?;
        self.scene.queue().present(surface_texture);
        Ok(())
    }

    fn acquire_frame(&mut self) -> EngineResult<Option<wgpu::SurfaceTexture>> {
        let Some(surface) = &self.surface else {
            return Ok(None);
        };
        match surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(frame) => Ok(Some(frame)),
            wgpu::CurrentSurfaceTexture::Suboptimal(frame) => {
                drop(frame);
                self.configure_surface();
                Ok(None)
            }
            wgpu::CurrentSurfaceTexture::Timeout | wgpu::CurrentSurfaceTexture::Occluded => {
                Ok(None)
            }
            wgpu::CurrentSurfaceTexture::Outdated => {
                self.configure_surface();
                Ok(None)
            }
            wgpu::CurrentSurfaceTexture::Lost => {
                self.recreate_surface()?;
                Ok(None)
            }
            wgpu::CurrentSurfaceTexture::Validation => Err(EngineError::Rendering(
                "validation error while acquiring the next frame".to_owned(),
            )),
        }
    }

    fn configure_surface(&self) {
        if let Some(surface) = &self.surface {
            surface.configure(self.scene.device(), &self.surface_config);
        }
    }

    fn recreate_surface(&mut self) -> EngineResult<()> {
        self.surface = Some(create_surface(&self.instance, &self.window)?);
        self.configure_surface();
        Ok(())
    }
}

fn initialization_error(reason: impl Into<String>) -> EngineError {
    EngineError::Initialization {
        subsystem: "renderer",
        reason: reason.into(),
    }
}

fn ensure_backend_is_available(backend: GraphicsBackend) -> EngineResult<()> {
    if wgpu::Instance::enabled_backend_features().intersects(backend.to_wgpu()) {
        Ok(())
    } else {
        Err(EngineError::UnsupportedPlatform(format!(
            "{backend} is not available on this platform"
        )))
    }
}

fn create_surface(
    instance: &wgpu::Instance,
    window: &Window,
) -> EngineResult<wgpu::Surface<'static>> {
    instance
        .create_surface(window.clone())
        .map_err(|error| initialization_error(error.to_string()))
}

fn request_adapter(
    instance: &wgpu::Instance,
    surface: &wgpu::Surface<'_>,
    backend: GraphicsBackend,
) -> EngineResult<wgpu::Adapter> {
    let options = wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::HighPerformance,
        compatible_surface: Some(surface),
        ..Default::default()
    };
    pollster::block_on(instance.request_adapter(&options)).map_err(|error| {
        initialization_error(format!("no GPU available for backend {backend}: {error}"))
    })
}

fn request_device(adapter: &wgpu::Adapter) -> EngineResult<(wgpu::Device, wgpu::Queue)> {
    let descriptor = wgpu::DeviceDescriptor {
        label: Some("star_render device"),
        // Conservative limits keep older GPUs and OpenGL ES devices supported,
        // while still allowing textures as large as the screen.
        required_limits: wgpu::Limits::downlevel_defaults().using_resolution(adapter.limits()),
        // The compressed texture formats the GPU reads, so textures made
        // for it upload as they are.
        required_features: compression_features(adapter),
        ..Default::default()
    };
    pollster::block_on(adapter.request_device(&descriptor))
        .map_err(|error| initialization_error(error.to_string()))
}

fn surface_configuration(
    surface: &wgpu::Surface<'_>,
    adapter: &wgpu::Adapter,
    size: WindowSize,
    vsync: bool,
) -> EngineResult<wgpu::SurfaceConfiguration> {
    let mut surface_config = surface
        .get_default_config(adapter, size.width.max(1), size.height.max(1))
        .ok_or_else(|| initialization_error("the GPU cannot draw into this window"))?;

    let capabilities = surface.get_capabilities(adapter);
    if let Some(srgb_format) = capabilities.formats.iter().find(|format| format.is_srgb()) {
        surface_config.format = *srgb_format;
    }
    surface_config.present_mode = if vsync {
        wgpu::PresentMode::AutoVsync
    } else {
        wgpu::PresentMode::AutoNoVsync
    };
    Ok(surface_config)
}
