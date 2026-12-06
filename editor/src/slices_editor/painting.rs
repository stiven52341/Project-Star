//! The painting mode of an image's tab (decision 88, part C): a pencil
//! and an eraser of a square brush, a fill, a picker of colors (also
//! Alt+click with any tool), and the color they paint, on the image's own
//! pixels. A copy of them is read the first time the mode is
//! used, and written back to the same file with “Save”; only PNG images
//! are painted, as JPEG would lose quality each time it is written. Each
//! stroke is undone and redone at once (`paint_history`).

use std::fs;
use std::path::Path;

use eframe::egui::{self, Color32, Stroke};
use star_engine::prelude::{AssetFolder, AssetPath};
use star_engine::star_assets::{ImageFormat, encode_png};
use star_engine::star_core::{Image, Rgba8};
use star_engine::star_render::PixelRegion;

use super::brush::{MAX_BRUSH, PixelPoint, brush_start, paint_line, stamp};
use super::fill::flood_fill;
use super::paint_history::PaintHistory;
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
    /// Paints the pixels of one color joined to the one clicked.
    Fill,
    /// Takes the color of the pixel clicked, then gives back the pencil.
    Picker,
}

impl Tool {
    /// Whether it paints with the brush, as wide as chosen.
    const fn uses_brush(self) -> bool {
        matches!(self, Self::Pencil | Self::Eraser)
    }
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
    /// The pixels as they were when the stroke going on began.
    stroke_before: Option<Image>,
    /// The strokes to undo and redo, and whether the pixels are saved.
    history: PaintHistory,
}

impl Default for Painting {
    fn default() -> Self {
        Self {
            pixels: None,
            tool: Tool::Pencil,
            color: DEFAULT_COLOR,
            brush: 1,
            last_point: None,
            stroke_before: None,
            history: PaintHistory::default(),
        }
    }
}

impl Painting {
    /// Whether the pixels changed since they were read or saved: a stroke
    /// going on counts.
    pub(super) fn is_unsaved(&self) -> bool {
        self.history.is_unsaved() || self.stroke_before.is_some()
    }

    /// Whether a stroke can be undone.
    pub(super) fn can_undo(&self) -> bool {
        self.history.can_undo()
    }

    /// Whether a stroke undone can be painted again.
    pub(super) fn can_redo(&self) -> bool {
        self.history.can_redo()
    }

    /// Undoes the last stroke (ending the one going on first). Returns the
    /// pixels if they changed, to show them.
    pub(super) fn undo(&mut self) -> Option<&Image> {
        self.end_stroke();
        let image = self.pixels.as_mut()?.as_mut().ok()?;
        self.history.undo(image).then_some(&*image)
    }

    /// Paints again the last stroke undone. Returns the pixels if they
    /// changed, to show them.
    pub(super) fn redo(&mut self) -> Option<&Image> {
        self.end_stroke();
        let image = self.pixels.as_mut()?.as_mut().ok()?;
        self.history.redo(image).then_some(&*image)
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
            ui.selectable_value(&mut self.tool, Tool::Fill, texts.fill());
            ui.selectable_value(&mut self.tool, Tool::Picker, texts.picker())
                .on_hover_text(texts.picker_hint());
            ui.separator();
            ui.label(texts.paint_color());
            ui.color_edit_button_srgba_unmultiplied(&mut self.color);
            ui.separator();
            ui.label(texts.brush_size());
            let brush = egui::DragValue::new(&mut self.brush)
                .range(1..=MAX_BRUSH)
                .suffix(" px");
            ui.add_enabled(self.tool.uses_brush(), brush);
        });
    }

    /// Paints where the primary button is held on the canvas, from where
    /// it was last frame (the fill and the picker act once, when it is
    /// pressed), and outlines the brush under the pointer. Returns the
    /// pixels if they changed, to show them.
    pub(super) fn paint(&mut self, ui: &egui::Ui, frame: &CanvasFrame) -> Option<&Image> {
        let pointer = frame
            .response
            .hover_pos()
            .or_else(|| frame.response.interact_pointer_pos())
            .map(|point| pixel_point(frame.to_pixels(point)));
        if let Some(point) = pointer {
            let size = if self.tool.uses_brush() {
                self.brush
            } else {
                1
            };
            paint_outline(ui, frame, point, size);
        }
        let held = frame.response.is_pointer_button_down_on()
            && ui.input(|input| input.pointer.primary_down());
        let Some(point) = pointer.filter(|_| held) else {
            self.end_stroke();
            return None;
        };
        let from = self.last_point.replace(point);
        let picking = self.tool == Tool::Picker || ui.input(|input| input.modifiers.alt);
        if picking {
            if from.is_none() {
                self.pick(point);
            }
            return None;
        }
        let image = self.pixels.as_mut()?.as_mut().ok()?;
        if from.is_none() {
            self.stroke_before = Some(image.clone());
        }
        let changed = match (self.tool, from) {
            (Tool::Fill, None) => fill_at(image, point, self.color),
            (Tool::Fill | Tool::Picker, _) => false,
            (Tool::Pencil, Some(from)) => paint_line(image, from, point, self.brush, self.color),
            (Tool::Pencil, None) => stamp(image, point, self.brush, self.color),
            (Tool::Eraser, Some(from)) => paint_line(image, from, point, self.brush, CLEAR),
            (Tool::Eraser, None) => stamp(image, point, self.brush, CLEAR),
        };
        changed.then_some(&*image)
    }

    /// Takes the color of the pixel at `point`, if it is on the image, and
    /// gives back the pencil if the picker took it.
    fn pick(&mut self, point: PixelPoint) {
        let picked = self.painted().and_then(|image| pixel_at(image, point));
        if let Some(color) = picked {
            self.color = color;
            if self.tool == Tool::Picker {
                self.tool = Tool::Pencil;
            }
        }
    }

    /// Ends the stroke going on, if one is, keeping it as a step to undo.
    fn end_stroke(&mut self) {
        self.last_point = None;
        let Some(before) = self.stroke_before.take() else {
            return;
        };
        if let Some(Ok(image)) = &self.pixels {
            self.history.record(&before, image);
        }
    }

    /// Writes the pixels to the image's file at `path` of the `assets`
    /// folder, if they changed.
    ///
    /// # Errors
    ///
    /// Why they could not be written.
    pub(super) fn save(&mut self, assets: &Path, path: &str) -> Result<(), String> {
        self.end_stroke();
        if !self.history.is_unsaved() {
            return Ok(());
        }
        let Some(image) = self.painted() else {
            return Ok(());
        };
        let bytes = encode_png(image).map_err(|error| error.to_string())?;
        fs::write(assets.join(path), bytes).map_err(|error| error.to_string())?;
        self.history.mark_saved();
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

/// The color of the pixel at `point` of `image`, if it is on it.
fn pixel_at(image: &Image, [x, y]: PixelPoint) -> Option<Rgba8> {
    image.pixel(u32::try_from(x).ok()?, u32::try_from(y).ok()?)
}

/// Fills from the pixel at `point`, if it is on `image`. Returns whether
/// a pixel changed.
fn fill_at(image: &mut Image, [x, y]: PixelPoint, color: Rgba8) -> bool {
    match (u32::try_from(x), u32::try_from(y)) {
        (Ok(x), Ok(y)) => flood_fill(image, [x, y], color),
        _ => false,
    }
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

        paint_pixel(&mut painting, [1, 0], [1, 2, 3, 4]);
        assert!(painting.is_unsaved());
        painting.save(&assets, "hero.png").expect("saved");

        let saved = decode_png(&fs::read(assets.join("hero.png")).expect("read")).expect("png");
        assert_eq!(saved.pixel(0, 0), Some([9; 4]));
        assert_eq!(saved.pixel(1, 0), Some([1, 2, 3, 4]));
        assert!(!painting.is_unsaved());
    }

    /// Paints a stroke of one pixel at `point`, as a click would.
    fn paint_pixel(painting: &mut Painting, point: PixelPoint, color: Rgba8) {
        let image = painting
            .pixels
            .as_mut()
            .and_then(|pixels| pixels.as_mut().ok());
        let image = image.expect("read");
        painting.stroke_before = Some(image.clone());
        assert!(stamp(image, point, 1, color));
        painting.end_stroke();
    }

    #[test]
    fn strokes_are_undone_and_redone_whole() {
        let assets = assets("undo");
        write_png(
            &assets,
            "hero.png",
            &Image::from_rgba8(2, 1, vec![0; 8]).expect("image"),
        );
        let mut painting = Painting::default();
        assert_eq!(painting.prepare(&assets, "hero.png"), None);
        paint_pixel(&mut painting, [0, 0], [5; 4]);
        paint_pixel(&mut painting, [1, 0], [6; 4]);

        let undone = painting.undo().map(|image| image.pixel(1, 0));
        assert_eq!(undone, Some(Some([0; 4])));
        assert_eq!(
            painting.painted().and_then(|image| image.pixel(0, 0)),
            Some([5; 4])
        );
        let redone = painting.redo().map(|image| image.pixel(1, 0));
        assert_eq!(redone, Some(Some([6; 4])));
        assert!(!painting.can_redo());
        assert!(painting.can_undo());
    }

    #[test]
    fn undoing_to_the_saved_pixels_leaves_nothing_to_save() {
        let assets = assets("undo_saved");
        write_png(
            &assets,
            "hero.png",
            &Image::from_rgba8(1, 1, vec![0; 4]).expect("image"),
        );
        let mut painting = Painting::default();
        assert_eq!(painting.prepare(&assets, "hero.png"), None);

        paint_pixel(&mut painting, [0, 0], [7; 4]);
        assert!(painting.is_unsaved());
        assert!(painting.undo().is_some());

        assert!(!painting.is_unsaved());
    }

    #[test]
    fn the_picker_takes_a_color_and_gives_back_the_pencil() {
        let assets = assets("picker");
        let pixels = [[0; 4], [1, 2, 3, 128]].concat();
        write_png(
            &assets,
            "hero.png",
            &Image::from_rgba8(2, 1, pixels).expect("image"),
        );
        let mut painting = Painting::default();
        assert_eq!(painting.prepare(&assets, "hero.png"), None);
        painting.tool = Tool::Picker;

        painting.pick([5, 0]);
        assert_eq!(
            (painting.color, painting.tool),
            (DEFAULT_COLOR, Tool::Picker)
        );
        painting.pick([1, 0]);

        assert_eq!(
            (painting.color, painting.tool),
            ([1, 2, 3, 128], Tool::Pencil)
        );
        painting.tool = Tool::Fill;
        painting.pick([0, 0]);
        assert_eq!((painting.color, painting.tool), ([0; 4], Tool::Fill));
    }

    #[test]
    fn fills_start_only_on_the_image() {
        let mut image = Image::from_rgba8(2, 1, vec![0; 8]).expect("image");

        assert!(!fill_at(&mut image, [-1, 0], [9; 4]));
        assert!(fill_at(&mut image, [1, 0], [9; 4]));

        assert_eq!(image.pixel(0, 0), Some([9; 4]));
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
