//! The image of the slices tab: the slices drawn over it, a click selects
//! one, dragging the one selected (or its handles) moves (or resizes) it,
//! and dragging anywhere else cuts a new one.

use eframe::egui::{self, Color32, Pos2, Stroke};
use star_engine::star_render::PixelRegion;
use star_engine::star_scene::ImageSlice;

use super::handles::{Handle, handle_at, handle_positions, moved};
use crate::image_canvas::{CanvasFrame, region_between, region_contains};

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
/// The side of a handle's square, in points.
const HANDLE_SIDE: f32 = 7.0;
/// The slices “Grid…” or “Automatic…” would cut.
const PREVIEW_STROKE: Stroke = Stroke {
    width: 1.5,
    color: Color32::from_rgb(120, 255, 140),
};
const HANDLE_FILL: Color32 = Color32::from_rgb(255, 210, 80);
const HANDLE_STROKE: Stroke = Stroke {
    width: 1.0,
    color: Color32::BLACK,
};

/// What a drag with the primary button is doing.
#[derive(Debug, Clone, Copy)]
enum Gesture {
    /// Cutting a new slice from this corner, in pixels.
    Cut { from: [u32; 2] },
    /// Moving the slice selected, which was at `original` when the drag
    /// began at the point `from`.
    Move {
        from: [u32; 2],
        original: PixelRegion,
    },
    /// Resizing the slice selected, which was at `original`, by a handle.
    Resize {
        handle: Handle,
        original: PixelRegion,
    },
}

/// What a drag did this frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Dragged {
    Nothing,
    /// The slice selected moved or changed size.
    Changed,
    /// A new slice was cut there, and the drag ended.
    Cut(PixelRegion),
}

/// The drag with the primary button on the canvas, kept between frames:
/// on a handle of the slice selected it resizes it, inside it it moves it,
/// and anywhere else it cuts a new slice.
#[derive(Debug, Default)]
pub(super) struct SliceDragging {
    gesture: Option<Gesture>,
    /// The slice being cut, once it has pixels.
    cutting: Option<PixelRegion>,
}

impl SliceDragging {
    /// Follows the primary button on the canvas, changing the slice
    /// `selected` of `slices` when it is moved or resized, with points
    /// snapped `step` pixels apart.
    pub(super) fn follow(
        &mut self,
        frame: &CanvasFrame,
        slices: &mut [ImageSlice],
        selected: Option<usize>,
        step: [u32; 2],
    ) -> Dragged {
        let response = &frame.response;
        let selected = selected.and_then(|index| slices.get_mut(index));
        if response.drag_started_by(egui::PointerButton::Primary)
            && let Some(point) = response.interact_pointer_pos()
        {
            let original = selected.as_ref().map(|slice| slice.region);
            self.gesture = Some(gesture_at(frame, point, original, step));
            self.cutting = None;
        }
        if response.drag_stopped() {
            self.gesture = None;
            return self.cutting.take().map_or(Dragged::Nothing, Dragged::Cut);
        }
        let (Some(gesture), Some(point)) = (self.gesture, response.interact_pointer_pos()) else {
            return Dragged::Nothing;
        };
        if !response.dragged_by(egui::PointerButton::Primary) {
            return Dragged::Nothing;
        }
        let to = frame.snapped(point, step);
        let changed = match gesture {
            Gesture::Cut { from } => {
                self.cutting = region_between(from, to);
                return Dragged::Nothing;
            }
            Gesture::Move { from, original } => Some(moved(original, from, to, frame.size)),
            Gesture::Resize { handle, original } => handle.resize(original, to),
        };
        match (selected, changed) {
            (Some(slice), Some(region)) if slice.region != region => {
                slice.region = region;
                Dragged::Changed
            }
            _ => Dragged::Nothing,
        }
    }

    /// The slice being cut, to draw it.
    pub(super) const fn cutting(&self) -> Option<PixelRegion> {
        self.cutting
    }

    /// Shows with the pointer what dragging does where it is: resizing on
    /// a handle of the slice selected, at `selected`, and moving inside it.
    pub(super) fn show_cursor(
        &self,
        ui: &egui::Ui,
        frame: &CanvasFrame,
        selected: Option<PixelRegion>,
    ) {
        let cursor = match self.gesture {
            Some(Gesture::Resize { handle, .. }) => Some(handle.cursor()),
            Some(Gesture::Move { .. }) => Some(egui::CursorIcon::Grabbing),
            Some(Gesture::Cut { .. }) => None,
            None => frame.response.hover_pos().and_then(|point| {
                let region = selected?;
                let rect = frame.region_on_screen(region);
                handle_at(rect, point).map(Handle::cursor).or_else(|| {
                    region_contains(region, frame.to_pixels(point))
                        .then_some(egui::CursorIcon::Grab)
                })
            }),
        };
        if let Some(cursor) = cursor {
            ui.ctx().set_cursor_icon(cursor);
        }
    }
}

/// What a drag beginning at `point` does: resize the slice selected, at
/// `selected`, by its handle there, move it if it is inside it, or else
/// cut a new slice.
fn gesture_at(
    frame: &CanvasFrame,
    point: Pos2,
    selected: Option<PixelRegion>,
    step: [u32; 2],
) -> Gesture {
    let from = frame.snapped(point, step);
    let Some(original) = selected else {
        return Gesture::Cut { from };
    };
    if let Some(handle) = handle_at(frame.region_on_screen(original), point) {
        Gesture::Resize { handle, original }
    } else if region_contains(original, frame.to_pixels(point)) {
        Gesture::Move { from, original }
    } else {
        Gesture::Cut { from }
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
    if let Some(slice) = selected.and_then(|index| slices.get(index)) {
        paint_handles(&painter, frame.region_on_screen(slice.region));
    }
    if let Some(region) = cutting {
        let rect = frame.region_on_screen(region);
        painter.rect_stroke(rect, 0.0, SELECTED_STROKE, egui::StrokeKind::Outside);
    }
}

/// The rectangles “Grid…” or “Automatic…” would cut, over the slices.
pub(super) fn paint_preview(ui: &egui::Ui, frame: &CanvasFrame, regions: &[PixelRegion]) {
    let painter = frame.painter(ui);
    for region in regions {
        let rect = frame.region_on_screen(*region);
        painter.rect_stroke(rect, 0.0, PREVIEW_STROKE, egui::StrokeKind::Inside);
    }
}

/// The handles of the slice selected, drawn at `rect`.
fn paint_handles(painter: &egui::Painter, rect: egui::Rect) {
    for position in handle_positions(rect) {
        let square = egui::Rect::from_center_size(position, egui::Vec2::splat(HANDLE_SIDE));
        painter.rect_filled(square, 0.0, HANDLE_FILL);
        painter.rect_stroke(square, 0.0, HANDLE_STROKE, egui::StrokeKind::Inside);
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
