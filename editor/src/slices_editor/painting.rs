//! The painting mode of an image's tab (decision 88, part C): a pencil
//! and an eraser of a square brush, and the color they paint, on the
//! image's own pixels. A copy of them is read the first time the mode is
//! used, and written back to the same file with “Save”; only PNG images
//! are painted, as JPEG would lose quality each time it is written.

use std::fs;
use std::path::Path;

use eframe::egui::{self, Color32, Stroke};
use star_engine::prelude::{AssetFolder, AssetPath};
use star_engine::star_assets::{ImageFormat, encode_png};
use star_engine::star_core::{Image, Rgba8};
use star_engine::star_render::PixelRegion;

use super::brush::{MAX_BRUSH, PixelPoint, brush_start, paint_line, stamp};
use crate::image_canvas::CanvasFrame;
use crate::texts;

/// What the pencil paints at first: opaque black.
const DEFAULT_COLOR: Rgba8 = [0, 0, 0, u8::MAX];
/// What the eraser leaves: a clear pixel.
const CLEAR: Rgba8 = [0; 4];
/// The outline of the brush under the pointer.
const BRUSH_OUTLINE: Stroke = Stroke {
    width: 1.0,
    color: Color32::from_rgb(255, 210, 80),
};

/// What a stroke does to the pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Tool {
    /// Paints with the color chosen.
    Pencil,
    /// Leaves the pixels clear.
    Eraser,
}

/// The painting mode of a tab: its tools, and the image's pixels once
/// read.
pub(super) struct Painting {
    /// The pixels being painted, or why they cannot be; `None` until the
    /// mode is first used.
    pixels: Option<Result<Image, String>>,
    tool: Tool,
    /// The pencil's color: red, green, blue and alpha, not premultiplied.
    color: Rgba8,
    /// The brush's side, in pixels.
    brush: u32,
    /// The pixel the stroke painted last frame, while one goes on.
    last_point: Option<PixelPoint>,
    /// Whether the pixels changed since they were read or saved.
    unsaved: bool,
}

impl Default for Painting {
    fn default() -> Self {
        Self {
            pixels: None,
            tool: Tool::Pencil,
            color: DEFAULT_COLOR,
            brush: 1,
            last_point: None,
            unsaved: false,
        }
    }
}

impl Painting {
    /// Whether the pixels changed since they were read or saved.
    pub(super) const fn is_unsaved(&self) -> bool {
        self.unsaved
    }

    /// The pixels as they are painted, if they were read: what “Grid…”
    /// and “Automatic…” cut, so unsaved strokes count.
    pub(super) fn painted(&self) -> Option<&Image> {
        self.pixels.as_ref().and_then(|pixels| pixels.as_ref().ok())
    }

    /// Reads the pixels of the image at `path` of the `assets` folder the
    /// first time. Returns why they cannot be painted, if they cannot.
    pub(super) fn prepare(&mut self, assets: &Path, path: &str) -> Option<&str> {
        let pixels = self.pixels.get_or_insert_with(|| read_pixels(assets, path));
        pixels.as_ref().err().map(String::as_str)
    }

    /// The pencil, the eraser, the color and the brush's size.
    pub(super) fn show_tools(&mut self, ui: &mut egui::Ui) {
        let texts = texts::current();
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.tool, Tool::Pencil, texts.pencil());
            ui.selectable_value(&mut self.tool, Tool::Eraser, texts.eraser());
            ui.separator();
            ui.label(texts.paint_color());
            ui.color_edit_button_srgba_unmultiplied(&mut self.color);
            ui.separator();
            ui.label(texts.brush_size());
            ui.add(
                egui::DragValue::new(&mut self.brush)
                    .range(1..=MAX_BRUSH)
                    .suffix(" px"),
            );
        });
    }

    /// Paints where the primary button is held on the canvas, from where
    /// it was last frame, and outlines the brush under the pointer.
    /// Returns the pixels if they changed, to show them.
    pub(super) fn paint(&mut self, ui: &egui::Ui, frame: &CanvasFrame) -> Option<&Image> {
        let pointer = frame
            .response
            .hover_pos()
            .or_else(|| frame.response.interact_pointer_pos())
            .map(|point| pixel_point(frame.to_pixels(point)));
        if let Some(point) = pointer {
            paint_outline(ui, frame, point, self.brush);
        }
        let held = frame.response.is_pointer_button_down_on()
            && ui.input(|input| input.pointer.primary_down());
        let Some(point) = pointer.filter(|_| held) else {
            self.last_point = None;
            return None;
        };
        let color = match self.tool {
            Tool::Pencil => self.color,
            Tool::Eraser => CLEAR,
        };
        let from = self.last_point.replace(point);
        let image = self.pixels.as_mut()?.as_mut().ok()?;
        let changed = match from {
            Some(from) => paint_line(image, from, point, self.brush, color),
            None => stamp(image, point, self.brush, color),
        };
        self.unsaved |= changed;
        changed.then_some(&*image)
    }

    /// Writes the pixels to the image's file at `path` of the `assets`
    /// folder, if they changed.
    ///
    /// # Errors
    ///
    /// Why they could not be written.
    pub(super) fn save(&mut self, assets: &Path, path: &str) -> Result<(), String> {
        if !self.unsaved {
            return Ok(());
        }
        let Some(image) = self.painted() else {
            return Ok(());
        };
        let bytes = encode_png(image).map_err(|error| error.to_string())?;
        fs::write(assets.join(path), bytes).map_err(|error| error.to_string())?;
        self.unsaved = false;
        Ok(())
    }
}

/// The pixels of the image at `path` of the `assets` folder, if it is a
/// PNG image that can be read.
fn read_pixels(assets: &Path, path: &str) -> Result<Image, String> {
    let image = AssetPath::new(path).map_err(|error| error.to_string())?;
    if ImageFormat::of(&image).ok() != Some(ImageFormat::Png) {
        return Err(texts::current().only_png_painted().to_owned());
    }
    AssetFolder::new(assets)
        .load_image(&image)
        .map_err(|error| error.to_string())
}

/// The pixel under `point`, in pixels of the image (with fractions).
fn pixel_point(point: egui::Pos2) -> PixelPoint {
    #[expect(
        clippy::cast_possible_truncation,
        reason = "the point is rounded down to its pixel on purpose, and images are far smaller than i64"
    )]
    let floor = |value: f32| value.floor() as i64;
    [floor(point.x), floor(point.y)]
}

/// The square the brush `size` pixels wide covers on `point`, outlined,
/// as far as it is on the image.
fn paint_outline(ui: &egui::Ui, frame: &CanvasFrame, point: PixelPoint, size: u32) {
    let [left, top] = brush_start(point, size);
    let clamp = |value: i64| u32::try_from(value.max(0)).unwrap_or(u32::MAX);
    let (x, y) = (clamp(left), clamp(top));
    let right = clamp(left + i64::from(size)).min(frame.size[0]);
    let bottom = clamp(top + i64::from(size)).min(frame.size[1]);
    if right <= x || bottom <= y {
        return;
    }
    let region = PixelRegion::new(x, y, right - x, bottom - y);
    frame.painter(ui).rect_stroke(
        frame.region_on_screen(region),
        0.0,
        BRUSH_OUTLINE,
        egui::StrokeKind::Outside,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use star_engine::star_assets::decode_png;

    fn assets(name: &str) -> std::path::PathBuf {
        let assets = std::env::temp_dir().join(format!("painting_{name}"));
        let _ = fs::remove_dir_all(&assets);
        fs::create_dir_all(&assets).expect("folder");
        assets
    }

    fn write_png(assets: &Path, name: &str, image: &Image) {
        fs::write(assets.join(name), encode_png(image).expect("encoded")).expect("written");
    }

    #[test]
    fn only_png_images_are_painted() {
        let assets = assets("formats");
        fs::write(assets.join("photo.jpg"), b"not read").expect("written");
        let mut painting = Painting::default();

        let refused = painting.prepare(&assets, "photo.jpg").map(str::to_owned);

        assert_eq!(
            refused.as_deref(),
            Some(texts::current().only_png_painted())
        );
        assert!(painting.painted().is_none());
    }

    #[test]
    fn painted_pixels_are_saved_to_the_same_file() {
        let assets = assets("save");
        let image = Image::from_rgba8(2, 1, vec![9; 8]).expect("image");
        write_png(&assets, "hero.png", &image);
        let mut painting = Painting::default();
        assert_eq!(painting.prepare(&assets, "hero.png"), None);

        let pixels = painting
            .pixels
            .as_mut()
            .and_then(|pixels| pixels.as_mut().ok());
        assert!(stamp(pixels.expect("read"), [1, 0], 1, [1, 2, 3, 4]));
        painting.unsaved = true;
        painting.save(&assets, "hero.png").expect("saved");

        let saved = decode_png(&fs::read(assets.join("hero.png")).expect("read")).expect("png");
        assert_eq!(saved.pixel(0, 0), Some([9; 4]));
        assert_eq!(saved.pixel(1, 0), Some([1, 2, 3, 4]));
        assert!(!painting.is_unsaved());
    }

    #[test]
    fn nothing_is_written_without_changes() {
        let assets = assets("unchanged");
        let mut painting = Painting::default();

        assert_eq!(painting.save(&assets, "missing.png"), Ok(()));
        assert!(!assets.join("missing.png").exists());
    }

    #[test]
    fn points_are_the_pixels_they_fall_in() {
        assert_eq!(pixel_point(egui::pos2(2.9, 0.1)), [2, 0]);
        assert_eq!(pixel_point(egui::pos2(-0.5, 3.0)), [-1, 3]);
    }
}
