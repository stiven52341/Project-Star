//! Images of the assets folder shown by the editor's own interface (a
//! sprite sheet, a sprite's region), loaded as egui textures.

use std::path::Path;

use eframe::egui;
use star_engine::prelude::{AssetFolder, AssetPath};

/// The image at `path` of the `assets` folder as a texture, kept sharp so
/// pixel art shows its pixels as they are when zoomed. `None` if it cannot
/// be loaded; the reason is logged.
pub(crate) fn load_image_texture(
    assets: &Path,
    path: &AssetPath,
    ctx: &egui::Context,
) -> Option<egui::TextureHandle> {
    let image = AssetFolder::new(assets)
        .load_image(path)
        .inspect_err(|error| log::warn!("{error}"))
        .ok()?;
    let size = [
        usize::try_from(image.width()).ok()?,
        usize::try_from(image.height()).ok()?,
    ];
    Some(ctx.load_texture(
        format!("image:{path}"),
        egui::ColorImage::from_rgba_unmultiplied(size, image.pixels()),
        egui::TextureOptions::NEAREST,
    ))
}
