//! An image of the assets folder on a canvas, zoomed and moved like a
//! graph, where rectangles of its pixels are chosen: the region window of a
//! sprite and the slices tab of an image (decision 88) draw on it.

use eframe::egui::{self, Color32, Pos2, Rect, Stroke, Vec2, pos2, vec2};
use star_engine::star_render::PixelRegion;
use star_engine::star_scene::ImageSlice;

use crate::canvas_view::{CanvasView, scroll_view};
use crate::texts;

/// The farthest the image gets: a big sheet still fits the canvas.
const MIN_ZOOM: f32 = 0.1;
/// The closest the image gets: a pixel as big as a thumb.
const MAX_ZOOM: f32 = 64.0;
/// From this zoom on, every pixel is outlined, so snapping can be seen.
const PIXEL_GRID_MIN_ZOOM: f32 = 8.0;
/// Grid lines closer than this, in points, are not drawn: they would
/// cover the image.
const MIN_GRID_SPACING: f32 = 4.0;
const CANVAS_BACKGROUND: Color32 = Color32::from_gray(30);
const IMAGE_BORDER: Stroke = Stroke {
    width: 1.0,
    color: Color32::from_gray(120),
};
const PIXEL_GRID_COLOR: Color32 = Color32::from_rgba_premultiplied(255, 255, 255, 24);
const CELL_GRID_COLOR: Color32 = Color32::from_rgba_premultiplied(120, 180, 255, 110);
const NAME_COLOR: Color32 = Color32::WHITE;
const NAME_BACKGROUND: Color32 = Color32::from_rgba_premultiplied(0, 0, 0, 160);
/// The size of the slices' names, in points.
const NAME_SIZE: f32 = 11.0;
/// Room around a name, in points.
const NAME_PADDING: f32 = 2.0;
/// Whole pixels: the step of snapping to them.
const PIXEL_STEP: [u32; 2] = [1, 1];

/// What rectangles dragged on the image snap to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Snap {
    /// The edges of whole pixels.
    Pixels,
    /// The edges of the cells of a grid.
    Cells,
}

/// How rectangles dragged on the image snap, chosen under it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Snapping {
    pub(crate) snap: Snap,
    /// Width and height of the grid's cells, in pixels.
    pub(crate) cell: [u32; 2],
}

impl Snapping {
    /// Snapping to pixels, with cells of `cell` pixels to switch to.
    pub(crate) const fn to_pixels(cell: [u32; 2]) -> Self {
        Self {
            snap: Snap::Pixels,
            cell,
        }
    }

    /// How many pixels apart, across and down, the points snapped to are.
    pub(crate) const fn step(self) -> [u32; 2] {
        match self.snap {
            Snap::Pixels => PIXEL_STEP,
            Snap::Cells => self.cell,
        }
    }

    /// “Snap to: Pixels / Cells”, and the cells' size while snapping to
    /// them, no bigger than an image of `image` pixels.
    pub(crate) fn show_row(&mut self, ui: &mut egui::Ui, image: [u32; 2]) {
        let texts = texts::current();
        ui.horizontal(|ui| {
            ui.label(texts.snap_to());
            ui.radio_value(&mut self.snap, Snap::Pixels, texts.snap_pixels());
            ui.radio_value(&mut self.snap, Snap::Cells, texts.snap_cells());
            if self.snap == Snap::Cells {
                ui.label(texts.cell_size());
                for (side, limit) in self.cell.iter_mut().zip(image) {
                    ui.add(egui::DragValue::new(side).range(1..=limit.max(1)));
                }
            }
        });
    }

    /// The cells' grid over the image of `frame`, while snapping to them.
    pub(crate) fn paint_cells(self, frame: &CanvasFrame, painter: &egui::Painter) {
        if self.snap == Snap::Cells {
            frame.paint_grid(painter, self.cell, CELL_GRID_COLOR);
        }
    }
}

/// How the image is shown, kept between frames.
#[derive(Clone)]
pub(crate) struct ImageCanvas {
    view: CanvasView,
    /// Whether the view was fit to the image yet: it needs the canvas.
    fitted: bool,
}

impl Default for ImageCanvas {
    fn default() -> Self {
        Self {
            view: CanvasView::with_zoom_limits(MIN_ZOOM, MAX_ZOOM),
            fitted: false,
        }
    }
}

impl ImageCanvas {
    /// Draws `image` on a canvas as wide as there is room for and `height`
    /// points high: the wheel or a pinch zooms, the middle or right button
    /// moves it. What is drawn over it, and what the primary button does,
    /// is left to the caller, through the frame returned.
    pub(crate) fn show(
        &mut self,
        ui: &mut egui::Ui,
        image: &egui::TextureHandle,
        height: f32,
    ) -> CanvasFrame {
        let size = image_size(image);
        let (space, response) = ui.allocate_exact_size(
            vec2(ui.available_width(), height),
            egui::Sense::click_and_drag(),
        );
        if !self.fitted {
            let whole = Rect::from_min_size(Pos2::ZERO, pixels_vec(size));
            self.view.show_all(whole, space.size());
            self.fitted = true;
        }
        scroll_view(ui, &mut self.view, &response, space.min);
        if response.dragged_by(egui::PointerButton::Middle)
            || response.dragged_by(egui::PointerButton::Secondary)
        {
            self.view.pan_by(response.drag_delta());
        }
        let frame = CanvasFrame {
            response,
            space,
            view: self.view,
            size,
        };
        frame.paint_image(ui, image);
        frame
    }
}

/// The canvas as it is drawn this frame.
pub(crate) struct CanvasFrame {
    /// What the pointer does on the canvas.
    pub(crate) response: egui::Response,
    /// Where the canvas is on the screen.
    pub(crate) space: Rect,
    view: CanvasView,
    /// The image's width and height, in pixels.
    pub(crate) size: [u32; 2],
}

impl CanvasFrame {
    /// The painter of the canvas, which draws nothing outside it.
    pub(crate) fn painter(&self, ui: &egui::Ui) -> egui::Painter {
        ui.painter_at(self.space)
    }

    /// Where `region` of the image is on the screen.
    pub(crate) fn region_on_screen(&self, region: PixelRegion) -> Rect {
        self.view
            .rect_to_screen(self.space.min, region_rect(region))
    }

    /// Where the whole image is on the screen.
    pub(crate) fn image_on_screen(&self) -> Rect {
        let whole = Rect::from_min_size(Pos2::ZERO, pixels_vec(self.size));
        self.view.rect_to_screen(self.space.min, whole)
    }

    /// The point of the image, in pixels, under `screen_point`.
    pub(crate) fn to_pixels(&self, screen_point: Pos2) -> Pos2 {
        self.view.to_graph(self.space.min, screen_point)
    }

    /// The corner of a cell `step` pixels big nearest to `screen_point`,
    /// on the image.
    pub(crate) fn snapped(&self, screen_point: Pos2, step: [u32; 2]) -> [u32; 2] {
        snap_point(self.to_pixels(screen_point), step, self.size)
    }

    /// Where the primary button clicked the canvas this frame, in pixels
    /// of the image.
    pub(crate) fn clicked_point(&self) -> Option<Pos2> {
        let response = &self.response;
        response
            .clicked_by(egui::PointerButton::Primary)
            .then(|| response.interact_pointer_pos())
            .flatten()
            .map(|point| self.to_pixels(point))
    }

    /// `name` at the top-left corner of `region`, on a dark band so it
    /// reads over any image, cut to the region.
    pub(crate) fn paint_name(&self, painter: &egui::Painter, region: PixelRegion, name: &str) {
        let rect = self.region_on_screen(region);
        let painter = painter.with_clip_rect(painter.clip_rect().intersect(rect));
        let galley = painter.layout_no_wrap(
            name.to_owned(),
            egui::FontId::proportional(NAME_SIZE),
            NAME_COLOR,
        );
        let padding = Vec2::splat(NAME_PADDING);
        let band = Rect::from_min_size(rect.min, galley.size() + padding * 2.0);
        painter.rect_filled(band, 0.0, NAME_BACKGROUND);
        painter.galley(rect.min + padding, galley, NAME_COLOR);
    }

    /// The pixel under the pointer, if it is on the image.
    pub(crate) fn hovered_pixel(&self) -> Option<[u32; 2]> {
        self.response
            .hover_pos()
            .and_then(|point| pixel_at(self.to_pixels(point), self.size))
    }

    /// Lines between cells `step` pixels big over the image, drawn only
    /// where they are far enough apart to leave the image visible.
    pub(crate) fn paint_grid(&self, painter: &egui::Painter, step: [u32; 2], color: Color32) {
        let image_rect = self.image_on_screen();
        let stroke = Stroke::new(1.0, color);
        let clip = painter.clip_rect().intersect(image_rect);
        let spacing = |pixels: u32| pixels_f32(pixels) * self.view.zoom();
        let (across, down) = (spacing(step[0]), spacing(step[1]));
        if across >= MIN_GRID_SPACING {
            for x in grid_lines(image_rect.left(), across, clip.x_range()) {
                painter.vline(x, clip.y_range(), stroke);
            }
        }
        if down >= MIN_GRID_SPACING {
            for y in grid_lines(image_rect.top(), down, clip.y_range()) {
                painter.hline(clip.x_range(), y, stroke);
            }
        }
    }

    /// The background, the image, its pixels when close enough, and its
    /// border.
    fn paint_image(&self, ui: &egui::Ui, image: &egui::TextureHandle) {
        let painter = self.painter(ui);
        let image_rect = self.image_on_screen();
        painter.rect_filled(self.space, 0.0, CANVAS_BACKGROUND);
        let whole = Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0));
        painter.image(image.id(), image_rect, whole, Color32::WHITE);
        if self.view.zoom() >= PIXEL_GRID_MIN_ZOOM {
            self.paint_grid(&painter, PIXEL_STEP, PIXEL_GRID_COLOR);
        }
        painter.rect_stroke(image_rect, 0.0, IMAGE_BORDER, egui::StrokeKind::Outside);
    }
}

/// The slice of `slices` at `point`, in pixels of the image: the last one
/// listed, as it is drawn over the others.
pub(crate) fn slice_at(slices: &[ImageSlice], point: Pos2) -> Option<usize> {
    slices
        .iter()
        .rposition(|slice| region_contains(slice.region, point))
}

/// The line under a canvas saying which pixel is under the pointer, empty
/// when it is off the image, so the layout does not jump.
pub(crate) fn pixel_under_pointer_label(ui: &mut egui::Ui, frame: &CanvasFrame) {
    match frame.hovered_pixel() {
        Some([x, y]) => ui.label(texts::current().pixel_under_pointer(x, y)),
        None => ui.label(""),
    };
}

/// The lines `spacing` apart from `start` that fall inside `visible`.
fn grid_lines(start: f32, spacing: f32, visible: egui::Rangef) -> impl Iterator<Item = f32> {
    let first = ((visible.min - start) / spacing).ceil().max(1.0);
    (0..)
        .map(move |line: u16| start + (first + f32::from(line)) * spacing)
        .take_while(move |x| *x < visible.max)
}

/// The nearest corner of a cell `step` pixels big to `point` (in pixels
/// of the image), inside an image of `image` pixels.
fn snap_point(point: Pos2, step: [u32; 2], image: [u32; 2]) -> [u32; 2] {
    let snap = |at: f32, step: u32, side: u32| {
        let step = pixels_f32(step.max(1));
        let snapped = ((at / step).round() * step).clamp(0.0, pixels_f32(side));
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "rounded and clamped between 0 and the image's side, a u32"
        )]
        let snapped = snapped as u32;
        snapped
    };
    [
        snap(point.x, step[0], image[0]),
        snap(point.y, step[1], image[1]),
    ]
}

/// The region between two corners, in any order; `None` if it has no
/// pixels.
pub(crate) fn region_between(from: [u32; 2], to: [u32; 2]) -> Option<PixelRegion> {
    let [x, y] = [from[0].min(to[0]), from[1].min(to[1])];
    let [width, height] = [from[0].abs_diff(to[0]), from[1].abs_diff(to[1])];
    (width > 0 && height > 0).then(|| PixelRegion::new(x, y, width, height))
}

/// Whether `point`, in pixels of the image, is inside `region`.
pub(crate) fn region_contains(region: PixelRegion, point: Pos2) -> bool {
    region_rect(region).contains(point)
}

/// The pixel of an image of `image` pixels at `point`, if it is on it.
fn pixel_at(point: Pos2, image: [u32; 2]) -> Option<[u32; 2]> {
    let inside = |at: f32, side: u32| (0.0..pixels_f32(side)).contains(&at);
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "checked to be between 0 and the image's side, a u32"
    )]
    let pixel = (inside(point.x, image[0]) && inside(point.y, image[1]))
        .then(|| [point.x.floor() as u32, point.y.floor() as u32]);
    pixel
}

/// Where `region` is, in pixels of the image.
fn region_rect(region: PixelRegion) -> Rect {
    Rect::from_min_size(
        pos2(pixels_f32(region.x), pixels_f32(region.y)),
        vec2(pixels_f32(region.width), pixels_f32(region.height)),
    )
}

/// The width and height of `image`, in pixels.
pub(crate) fn image_size(image: &egui::TextureHandle) -> [u32; 2] {
    image
        .size()
        .map(|side| u32::try_from(side).unwrap_or(u32::MAX))
}

fn pixels_vec(size: [u32; 2]) -> Vec2 {
    vec2(pixels_f32(size[0]), pixels_f32(size[1]))
}

fn pixels_f32(pixels: u32) -> f32 {
    #[expect(
        clippy::cast_precision_loss,
        reason = "image sides fit the GPU's limits, far below 2^24, exact in f32"
    )]
    let pixels = pixels as f32;
    pixels
}

#[cfg(test)]
mod tests {
    use super::*;

    const IMAGE: [u32; 2] = [64, 32];

    #[test]
    fn points_snap_to_the_nearest_pixel_edge() {
        assert_eq!(snap_point(pos2(3.4, 7.6), [1, 1], IMAGE), [3, 8]);
    }

    #[test]
    fn points_snap_to_the_nearest_cell_corner() {
        assert_eq!(snap_point(pos2(23.0, 9.0), [16, 16], IMAGE), [16, 16]);
        assert_eq!(snap_point(pos2(25.0, 7.0), [16, 16], IMAGE), [32, 0]);
    }

    #[test]
    fn snapped_points_stay_on_the_image() {
        assert_eq!(snap_point(pos2(-10.0, 500.0), [1, 1], IMAGE), [0, 32]);
    }

    #[test]
    fn regions_go_between_two_corners_in_any_order() {
        let region = PixelRegion::new(16, 8, 32, 16);

        assert_eq!(region_between([16, 8], [48, 24]), Some(region));
        assert_eq!(region_between([48, 24], [16, 8]), Some(region));
        assert_eq!(region_between([48, 8], [16, 24]), Some(region));
    }

    #[test]
    fn regions_without_pixels_are_not_made() {
        assert_eq!(region_between([16, 8], [16, 24]), None);
        assert_eq!(region_between([16, 8], [48, 8]), None);
    }

    #[test]
    fn snapping_steps_by_pixels_or_by_cells() {
        let mut snapping = Snapping::to_pixels([16, 8]);
        assert_eq!(snapping.step(), [1, 1]);

        snapping.snap = Snap::Cells;
        assert_eq!(snapping.step(), [16, 8]);
    }

    #[test]
    fn regions_contain_the_points_of_their_pixels() {
        let region = PixelRegion::new(16, 8, 32, 16);

        assert!(region_contains(region, pos2(16.0, 8.0)));
        assert!(region_contains(region, pos2(47.5, 23.5)));
        assert!(!region_contains(region, pos2(15.9, 10.0)));
        assert!(!region_contains(region, pos2(20.0, 24.5)));
    }

    fn sky_and_sun() -> Vec<ImageSlice> {
        vec![
            ImageSlice::new("sky", PixelRegion::new(0, 0, 32, 32)),
            ImageSlice::new("sun", PixelRegion::new(8, 8, 8, 8)),
        ]
    }

    #[test]
    fn the_slice_drawn_on_top_is_found_first() {
        assert_eq!(slice_at(&sky_and_sun(), pos2(10.0, 10.0)), Some(1));
        assert_eq!(slice_at(&sky_and_sun(), pos2(2.0, 30.0)), Some(0));
    }

    #[test]
    fn no_slice_is_found_where_there_is_none() {
        assert_eq!(slice_at(&sky_and_sun(), pos2(40.0, 10.0)), None);
        assert_eq!(slice_at(&[], pos2(1.0, 1.0)), None);
    }

    #[test]
    fn the_pixel_under_a_point_is_found_only_on_the_image() {
        assert_eq!(pixel_at(pos2(10.5, 3.9), IMAGE), Some([10, 3]));
        assert_eq!(pixel_at(pos2(64.0, 3.0), IMAGE), None);
        assert_eq!(pixel_at(pos2(-0.5, 3.0), IMAGE), None);
    }

    #[test]
    fn grid_lines_fall_inside_what_is_visible() {
        let lines: Vec<f32> = grid_lines(0.0, 10.0, egui::Rangef::new(15.0, 45.0)).collect();

        assert_eq!(lines, [20.0, 30.0, 40.0]);
    }

    #[test]
    fn grid_lines_skip_the_image_edge() {
        let lines: Vec<f32> = grid_lines(0.0, 10.0, egui::Rangef::new(0.0, 25.0)).collect();

        assert_eq!(lines, [10.0, 20.0]);
    }

    #[test]
    fn region_rects_are_in_pixels_of_the_image() {
        let rect = region_rect(PixelRegion::new(16, 8, 32, 16));

        assert_eq!(rect, Rect::from_min_max(pos2(16.0, 8.0), pos2(48.0, 24.0)));
    }
}
