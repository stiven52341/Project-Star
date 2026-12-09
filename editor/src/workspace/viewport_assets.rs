//! The textures and meshes the view has made for the open scene, each
//! made once: the images of the project's assets folder (made again when
//! their files change: painted in the editor or elsewhere), the meshes of
//! unit shapes and the 3D models. Meshes show their images compressed for
//! the GPU once the editor has compressed them, as games do; until then,
//! and on GPUs that read none of the formats, the plain image.

use std::collections::HashSet;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use star_engine::ImageSettingsLibrary;
use star_engine::prelude::{AssetFolder, AssetPath, Mesh3dId, MeshShape, TextureFilter, TextureId};
use star_engine::star_assets::{FileWatcher, TextureCache};
use star_engine::star_core::CompressedImage;
use star_engine::star_render::PixelRegion;
use star_engine::star_render::TextureOptions;
use star_engine::star_scene::{ImageSettings, ShownModel, TextureImport};
use star_render::interop::OffscreenRenderer;
use star_render::upload_model;

use crate::scene_editor::SceneGpu;

/// What was made, or `None` for what could not be: it is not tried again
/// every frame, and its warning is logged once.
pub(crate) struct ViewportAssets {
    folder: AssetFolder,
    /// Each image made into a texture: the same image on a sprite and on
    /// a mesh is two textures.
    textures: Vec<MadeTexture>,
    /// The images' textures compressed for the GPU.
    cache: TextureCache,
    meshes: Vec<(MeshShape, Option<Mesh3dId>)>,
    models: Vec<(AssetPath, Option<Arc<ShownModel>>)>,
    /// The images' settings, read again when they change, so the
    /// sprites that name a slice follow it, and meshes the textures'
    /// settings.
    image_settings: ImageSettingsLibrary,
    /// The files of the images made into textures, their settings and
    /// their compressed textures' stamps, known by the image.
    image_files: FileWatcher<AssetPath>,
    /// The images whose files are watched, each once.
    watched: HashSet<AssetPath>,
    /// Images whose files changed, to make into their textures again.
    changed_images: Vec<AssetPath>,
}

/// An image made into a texture, or `None` if it could not be.
struct MadeTexture {
    image: AssetPath,
    options: TextureOptions,
    /// Whether it is on 3D meshes, which may take it compressed.
    surface: bool,
    texture: Option<TextureId>,
}

impl ViewportAssets {
    /// Reads images from the `assets` folder, and meshes' compressed
    /// textures from `cache`.
    pub(crate) fn new(assets: &Path, cache: TextureCache) -> Self {
        let folder = AssetFolder::new(assets);
        Self {
            cache,
            image_settings: ImageSettingsLibrary::new(folder.clone(), true),
            folder,
            textures: Vec::new(),
            meshes: Vec::new(),
            models: Vec::new(),
            image_files: FileWatcher::default(),
            watched: HashSet::new(),
            changed_images: Vec::new(),
        }
    }

    /// Lets `elapsed` time pass, reading again the settings of images
    /// whose files changed, and noting the images whose files changed.
    pub(crate) fn follow_changed_files(&mut self, elapsed: Duration) {
        self.image_settings.forget_changed(elapsed);
        let changed = &mut self.changed_images;
        self.image_files.poll(elapsed, |image| {
            if !changed.contains(image) {
                changed.push(image.clone());
            }
        });
    }

    /// Makes what is missing with `renderer`, after making again the
    /// textures of the images that changed.
    pub(crate) fn with<'assets>(
        &'assets mut self,
        renderer: &'assets mut OffscreenRenderer,
    ) -> impl SceneGpu + 'assets {
        self.replace_changed_textures(renderer);
        Loader {
            assets: self,
            renderer,
        }
    }

    /// Gives the textures of the images that changed their new pixels
    /// (compressed or not, as their settings now say). One that could not
    /// be made before is tried again.
    fn replace_changed_textures(&mut self, renderer: &mut OffscreenRenderer) {
        for image in std::mem::take(&mut self.changed_images) {
            let Some(pixels) = self
                .folder
                .load_image(&image)
                .inspect_err(|error| log::warn!("{error}"))
                .ok()
            else {
                continue;
            };
            // Read now: the settings' library may not have noticed yet.
            let import = ImageSettings::read(&self.folder, &image)
                .map(|settings| settings.texture)
                .unwrap_or_default();
            let on_surface = self
                .textures
                .iter()
                .any(|made| made.image == image && made.surface);
            let compressed = on_surface
                .then(|| self.compressed(&image, import, renderer))
                .flatten();
            self.textures
                .retain(|made| made.image != image || made.texture.is_some());
            for made in self.textures.iter().filter(|made| made.image == image) {
                let Some(texture) = made.texture else {
                    continue;
                };
                let replaced = match compressed.as_ref().filter(|_| made.surface) {
                    Some(blocks) => {
                        renderer.replace_compressed_texture(texture, blocks, made.options)
                    }
                    None => renderer.replace_texture(texture, &pixels, made.options),
                };
                if let Err(error) = replaced {
                    log::warn!("{error}");
                }
            }
        }
    }

    /// The kept texture of `image` compressed in a format `renderer` reads,
    /// if `import` asks for compression and it is current.
    fn compressed(
        &self,
        image: &AssetPath,
        import: TextureImport,
        renderer: &OffscreenRenderer,
    ) -> Option<CompressedImage> {
        let request = import.compression_request()?;
        let source = self.folder.read(image).ok()?;
        self.cache
            .read(image, &source, request, &renderer.compressed_formats())
            .inspect_err(|error| log::warn!("{error}"))
            .ok()
            .flatten()
    }

    /// Starts watching the file of `image`, its settings and its
    /// compressed textures, the first time it is made into a texture.
    fn watch_image(&mut self, image: &AssetPath) {
        if !self.watched.insert(image.clone()) {
            return;
        }
        let settings = ImageSettings::path_of(image).ok();
        let files = [Some(image.clone()), settings]
            .into_iter()
            .flatten()
            .filter_map(|path| self.folder.file_of(&path));
        for file in files.chain([self.cache.stamp_of(image)]) {
            self.image_files.watch(image.clone(), file);
        }
    }
}

impl Loader<'_> {
    /// The texture of the image at `path` made with `options`, made the
    /// first time; on a mesh (`surface`), compressed as `import` says.
    fn texture_with(
        &mut self,
        path: &AssetPath,
        options: TextureOptions,
        surface: Option<TextureImport>,
    ) -> Option<TextureId> {
        let on_surface = surface.is_some();
        if let Some(made) = self.assets.textures.iter().find(|made| {
            made.image == *path && made.options == options && made.surface == on_surface
        }) {
            return made.texture;
        }
        self.assets.watch_image(path);
        let compressed =
            surface.and_then(|import| self.assets.compressed(path, import, self.renderer));
        let texture = match compressed {
            Some(blocks) => self.renderer.create_compressed_texture(&blocks, options),
            None => self
                .assets
                .folder
                .load_image(path)
                .and_then(|image| self.renderer.create_texture(&image, options)),
        }
        .inspect_err(|error| log::warn!("{error}"))
        .ok();
        self.assets.textures.push(MadeTexture {
            image: path.clone(),
            options,
            surface: on_surface,
            texture,
        });
        texture
    }
}

struct Loader<'assets> {
    assets: &'assets mut ViewportAssets,
    renderer: &'assets mut OffscreenRenderer,
}

impl SceneGpu for Loader<'_> {
    fn texture(&mut self, path: &AssetPath, filter: TextureFilter) -> Option<TextureId> {
        self.texture_with(path, filter.into(), None)
    }

    fn surface_texture(&mut self, path: &AssetPath, filter: TextureFilter) -> Option<TextureId> {
        let import = self.assets.image_settings.texture_import(path);
        self.texture_with(path, import.options(filter), Some(import))
    }

    fn texture_size(&self, texture: TextureId) -> Option<[u32; 2]> {
        self.renderer.texture_size(texture)
    }

    fn slice_region(&mut self, image: &AssetPath, slice: &str) -> Option<PixelRegion> {
        self.assets.image_settings.region_of(image, slice)
    }

    fn mesh(&mut self, unit: MeshShape) -> Option<Mesh3dId> {
        let meshes = &mut self.assets.meshes;
        if let Some((_, mesh)) = meshes.iter().find(|(built, _)| *built == unit) {
            return *mesh;
        }
        let mesh = unit
            .to_mesh_data()
            .and_then(|data| self.renderer.create_mesh_3d(&data))
            .inspect_err(|error| log::warn!("{error}"))
            .ok();
        meshes.push((unit, mesh));
        mesh
    }

    fn model(&mut self, file: &AssetPath) -> Option<Arc<ShownModel>> {
        if let Some((_, shown)) = self.assets.models.iter().find(|(read, _)| read == file) {
            return shown.clone();
        }
        // Both closures need the renderer, one after the other.
        let renderer = std::cell::RefCell::new(&mut *self.renderer);
        let shown = self
            .assets
            .folder
            .load_model(file)
            .and_then(|model| {
                upload_model(
                    &model,
                    |image| {
                        renderer
                            .borrow_mut()
                            .create_texture(image, TextureFilter::Smooth)
                    },
                    |mesh| renderer.borrow_mut().create_mesh_3d(mesh),
                )
                .map(|parts| Arc::new(ShownModel::new(&model, parts)))
            })
            .inspect_err(|error| log::warn!("{error}"))
            .ok();
        self.assets.models.push((file.clone(), shown.clone()));
        shown
    }
}
