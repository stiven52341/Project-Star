//! The image of a `.frames` file seen by its slices, for clips that show
//! slices instead of cells (decision 88, part B4): the image on the canvas
//! of the slices tab (zoomed and moved the same way), its slices outlined
//! with their names, those of the clip selected marked, and a click adding
//! one to the clip.

use std::path::Path;

use eframe::egui::{self, Color32, Rect, Stroke};
use star_engine::prelude::AssetPath;
use star_engine::star_assets::AssetFolder;
use star_engine::star_render::PixelRegion;
use star_engine::star_scene::{ImageSettings, ImageSlice};

use crate::image_canvas::{CanvasFrame, ImageCanvas, image_size, slice_at};

const SLICE_STROKE: Stroke = Stroke {
    width: 1.0,
    color: Color32::from_rgba_premultiplied(255, 255, 255, 170),
};
const HOVER_STROKE: Stroke = Stroke {
    width: 2.0,
    color: Color32::from_rgb(255, 210, 80),
};
const CLIP_SLICE_COLOR: Color32 = Color32::from_rgba_premultiplied(40, 110, 200, 90);

/// The slices of the image at `texture` of the `assets` folder, or why its
/// settings cannot be read.
pub(super) fn image_slices(assets: &Path, texture: &AssetPath) -> Result<Vec<ImageSlice>, String> {
    ImageSettings::read(&AssetFolder::new(assets), texture)
        .map(|settings| settings.slices)
        .map_err(|error| error.to_string())
}

/// Draws `image` on `canvas` in the space left, with its `slices`, marking
/// those `clip` shows. Returns the name of the slice clicked.
pub(super) fn show_slice_sheet(
    ui: &mut egui::Ui,
    canvas: &mut ImageCanvas,
    image: &egui::TextureHandle,
    slices: &[ImageSlice],
    clip: &[String],
) -> Option<String> {
    let frame = canvas.show(ui, image, ui.available_height());
    paint_slices(ui, &frame, slices, clip);
    frame
        .clicked_point()
        .and_then(|point| slice_at(slices, point))
        .and_then(|index| slices.get(index))
        .map(|slice| slice.name.clone())
}

/// Each slice outlined with its name, filled if the clip shows it, and the
/// one under the pointer highlighted.
fn paint_slices(ui: &egui::Ui, frame: &CanvasFrame, slices: &[ImageSlice], clip: &[String]) {
    let painter = frame.painter(ui);
    let hovered = frame
        .response
        .hover_pos()
        .and_then(|point| slice_at(slices, frame.to_pixels(point)));
    for (index, slice) in slices.iter().enumerate() {
        let rect = frame.region_on_screen(slice.region);
        if clip.contains(&slice.name) {
            painter.rect_filled(rect, 0.0, CLIP_SLICE_COLOR);
        }
        let stroke = if hovered == Some(index) {
            HOVER_STROKE
        } else {
            SLICE_STROKE
        };
        painter.rect_stroke(rect, 0.0, stroke, egui::StrokeKind::Outside);
        frame.paint_name(&painter, slice.region, &slice.name);
    }
}

/// The part of `image` that the slice `name` of `slices` is, as texture
/// coordinates from 0 to 1, for the preview; `None` if the image has no
/// such slice.
pub(super) fn slice_uv(
    image: &egui::TextureHandle,
    slices: &[ImageSlice],
    name: &str,
) -> Option<Rect> {
    let slice = slices.iter().find(|slice| slice.name == name)?;
    Some(region_uv(slice.region, image_size(image)))
}

/// `region` of an image of `size` pixels, as texture coordinates.
fn region_uv(region: PixelRegion, size: [u32; 2]) -> Rect {
    #[expect(
        clippy::cast_precision_loss,
        reason = "image sides fit the GPU's limits, far below 2^24, exact in f32"
    )]
    let pixels = |value: u32| value as f32;
    let [width, height] = size.map(|side| pixels(side.max(1)));
    Rect::from_min_size(
        egui::pos2(pixels(region.x) / width, pixels(region.y) / height),
        egui::vec2(pixels(region.width) / width, pixels(region.height) / height),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn regions_are_parts_of_the_image_from_zero_to_one() {
        let uv = region_uv(PixelRegion::new(16, 0, 16, 8), [32, 16]);

        assert_eq!(
            uv,
            Rect::from_min_size(egui::pos2(0.5, 0.0), egui::vec2(0.5, 0.5))
        );
    }

    #[test]
    fn settings_that_cannot_be_read_say_why() {
        let assets = std::env::temp_dir().join("frames_editor_slice_sheet_broken");
        let _ = std::fs::remove_dir_all(&assets);
        std::fs::create_dir_all(&assets).expect("folder");
        std::fs::write(assets.join("hero.png.image"), "broken").expect("settings");
        let texture = AssetPath::new("hero.png").expect("path");

        assert!(image_slices(&assets, &texture).is_err());
        std::fs::remove_file(assets.join("hero.png.image")).expect("removed");
        assert_eq!(image_slices(&assets, &texture), Ok(Vec::new()));
    }
}
