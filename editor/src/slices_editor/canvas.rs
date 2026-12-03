//! The image of the slices tab: the slices drawn over it, a click selects
//! one, and dragging where there is none cuts a new one.

use eframe::egui::{self, Color32, Pos2, Stroke};
use star_engine::star_render::PixelRegion;
use star_engine::star_scene::ImageSlice;

use crate::image_canvas::{CanvasFrame, region_between, region_contains};

/// New slices snap to whole pixels.
const PIXEL_STEP: [u32; 2] = [1, 1];
const SLICE_STROKE: Stroke = Stroke {
    width: 1.0,
    color: Color32::from_rgb(120, 200, 255),
};
const SELECTED_STROKE: Stroke = Stroke {
    width: 2.0,
    color: Color32::from_rgb(255, 210, 80),
};
const SELECTED_FILL: Color32 = Color32::from_rgba_premultiplied(60, 50, 20, 60);
const NAME_COLOR: Color32 = Color32::WHITE;
const NAME_BACKGROUND: Color32 = Color32::from_rgba_premultiplied(0, 0, 0, 160);
/// The size of the slices' names, in points.
const NAME_SIZE: f32 = 11.0;
/// Room around a name, in points.
const NAME_PADDING: f32 = 2.0;

/// A slice being cut by dragging, kept between frames.
#[derive(Debug, Default)]
pub(super) struct SliceDrawing {
    /// The corner where the drag began, in pixels.
    from: Option<[u32; 2]>,
    /// The rectangle from there to the pointer, once it has pixels.
    current: Option<PixelRegion>,
}

impl SliceDrawing {
    /// Follows the primary button on the canvas. Returns the rectangle cut
    /// when the drag ends with one.
    pub(super) fn follow(&mut self, frame: &CanvasFrame) -> Option<PixelRegion> {
        let response = &frame.response;
        if response.drag_started_by(egui::PointerButton::Primary) {
            self.from = response
                .interact_pointer_pos()
                .map(|point| frame.snapped(point, PIXEL_STEP));
            self.current = None;
        }
        if response.dragged_by(egui::PointerButton::Primary)
            && let Some((from, point)) = self.from.zip(response.interact_pointer_pos())
        {
            self.current = region_between(from, frame.snapped(point, PIXEL_STEP));
        }
        if response.drag_stopped() {
            self.from = None;
            return self.current.take();
        }
        None
    }

    /// The rectangle being cut, to draw it.
    pub(super) const fn current(&self) -> Option<PixelRegion> {
        self.current
    }
}

/// Where the primary button clicked the canvas this frame, in pixels of
/// the image.
pub(super) fn clicked_point(frame: &CanvasFrame) -> Option<Pos2> {
    let response = &frame.response;
    response
        .clicked_by(egui::PointerButton::Primary)
        .then(|| response.interact_pointer_pos())
        .flatten()
        .map(|point| frame.to_pixels(point))
}

/// The slice at `point`, in pixels of the image: the last one listed, as
/// it is drawn over the others.
pub(super) fn slice_at(slices: &[ImageSlice], point: Pos2) -> Option<usize> {
    slices
        .iter()
        .rposition(|slice| region_contains(slice.region, point))
}

/// The slices over the image, the one selected marked, with their names,
/// and the one being cut.
pub(super) fn paint_slices(
    ui: &egui::Ui,
    frame: &CanvasFrame,
    slices: &[ImageSlice],
    selected: Option<usize>,
    cutting: Option<PixelRegion>,
) {
    let painter = frame.painter(ui);
    for (index, slice) in slices.iter().enumerate() {
        let rect = frame.region_on_screen(slice.region);
        if selected == Some(index) {
            painter.rect_filled(rect, 0.0, SELECTED_FILL);
            painter.rect_stroke(rect, 0.0, SELECTED_STROKE, egui::StrokeKind::Outside);
        } else {
            painter.rect_stroke(rect, 0.0, SLICE_STROKE, egui::StrokeKind::Outside);
        }
        paint_name(&painter.with_clip_rect(rect), rect.min, &slice.name);
    }
    if let Some(region) = cutting {
        let rect = frame.region_on_screen(region);
        painter.rect_stroke(rect, 0.0, SELECTED_STROKE, egui::StrokeKind::Outside);
    }
}

/// A slice's name at its top-left corner, on a dark band so it reads over
/// any image. The painter clips it to the slice.
fn paint_name(painter: &egui::Painter, corner: Pos2, name: &str) {
    let galley = painter.layout_no_wrap(
        name.to_owned(),
        egui::FontId::proportional(NAME_SIZE),
        NAME_COLOR,
    );
    let text_at = corner + egui::vec2(NAME_PADDING, NAME_PADDING);
    let band =
        egui::Rect::from_min_size(corner, galley.size() + egui::vec2(2.0, 2.0) * NAME_PADDING);
    painter.rect_filled(band, 0.0, NAME_BACKGROUND);
    painter.galley(text_at, galley, NAME_COLOR);
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::pos2;

    fn slices() -> Vec<ImageSlice> {
        vec![
            ImageSlice::new("sky", PixelRegion::new(0, 0, 32, 32)),
            ImageSlice::new("sun", PixelRegion::new(8, 8, 8, 8)),
        ]
    }

    #[test]
    fn the_slice_drawn_on_top_is_found_first() {
        assert_eq!(slice_at(&slices(), pos2(10.0, 10.0)), Some(1));
        assert_eq!(slice_at(&slices(), pos2(2.0, 30.0)), Some(0));
    }

    #[test]
    fn no_slice_is_found_where_there_is_none() {
        assert_eq!(slice_at(&slices(), pos2(40.0, 10.0)), None);
        assert_eq!(slice_at(&[], pos2(1.0, 1.0)), None);
    }
}
