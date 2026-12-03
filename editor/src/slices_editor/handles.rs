//! The handles of the slice selected: one at each corner and one at the
//! middle of each side, dragged to resize it; dragging inside it moves it.
//! Everything here is in whole pixels of the image, already snapped.

use eframe::egui::{self, Pos2, Rect};
use star_engine::star_render::PixelRegion;

use crate::image_canvas::region_between;

/// How near a handle, in points, the pointer takes it.
const HANDLE_REACH: f32 = 7.0;

/// Which edge of a slice a handle moves along one axis.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Edge {
    /// The left or top one.
    Start,
    /// Neither: the handle is at the middle of a side.
    Middle,
    /// The right or bottom one.
    End,
}

/// A handle of a slice: what it moves across and down.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Handle {
    across: Edge,
    down: Edge,
}

/// Every handle of a slice: its corners and the middles of its sides.
const HANDLES: [Handle; 8] = {
    use Edge::{End, Middle, Start};
    [
        Handle::new(Start, Start),
        Handle::new(Middle, Start),
        Handle::new(End, Start),
        Handle::new(Start, Middle),
        Handle::new(End, Middle),
        Handle::new(Start, End),
        Handle::new(Middle, End),
        Handle::new(End, End),
    ]
};

impl Handle {
    const fn new(across: Edge, down: Edge) -> Self {
        Self { across, down }
    }

    /// Where it is on a slice drawn at `rect`.
    fn position(self, rect: Rect) -> Pos2 {
        let along = |edge: Edge, range: egui::Rangef| match edge {
            Edge::Start => range.min,
            Edge::Middle => range.center(),
            Edge::End => range.max,
        };
        egui::pos2(
            along(self.across, rect.x_range()),
            along(self.down, rect.y_range()),
        )
    }

    /// The pointer's look over it, showing which way it resizes.
    pub(super) const fn cursor(self) -> egui::CursorIcon {
        use Edge::{End, Middle, Start};
        match (self.across, self.down) {
            (Middle, _) => egui::CursorIcon::ResizeVertical,
            (_, Middle) => egui::CursorIcon::ResizeHorizontal,
            (Start, Start) | (End, End) => egui::CursorIcon::ResizeNwSe,
            (Start, End) | (End, Start) => egui::CursorIcon::ResizeNeSw,
        }
    }

    /// `region` with the edges this handle moves taken to `corner`. `None`
    /// if that leaves it without pixels.
    pub(super) fn resize(self, region: PixelRegion, corner: [u32; 2]) -> Option<PixelRegion> {
        let edges = |edge: Edge, start: u32, length: u32, at: u32| {
            let end = start.saturating_add(length);
            match edge {
                Edge::Start => (at, end),
                Edge::Middle => (start, end),
                Edge::End => (start, at),
            }
        };
        let (left, right) = edges(self.across, region.x, region.width, corner[0]);
        let (top, bottom) = edges(self.down, region.y, region.height, corner[1]);
        region_between([left, top], [right, bottom])
    }
}

/// The positions of the handles of a slice drawn at `rect`.
pub(super) fn handle_positions(rect: Rect) -> impl Iterator<Item = Pos2> {
    HANDLES.into_iter().map(move |handle| handle.position(rect))
}

/// The handle of a slice drawn at `rect` nearest to `pointer`, if it is
/// near enough to take it.
pub(super) fn handle_at(rect: Rect, pointer: Pos2) -> Option<Handle> {
    HANDLES
        .into_iter()
        .map(|handle| (handle, handle.position(rect).distance(pointer)))
        .filter(|(_, distance)| *distance <= HANDLE_REACH)
        .min_by(|(_, one), (_, other)| one.total_cmp(other))
        .map(|(handle, _)| handle)
}

/// `region` moved as far as the pointer went, from the point `from` to the
/// point `to`, kept whole on an image of `image` pixels.
pub(super) fn moved(
    region: PixelRegion,
    from: [u32; 2],
    to: [u32; 2],
    image: [u32; 2],
) -> PixelRegion {
    let shift = |at: u32, length: u32, side: u32, from: u32, to: u32| {
        let target = i64::from(at) + i64::from(to) - i64::from(from);
        let farthest = i64::from(side.saturating_sub(length));
        u32::try_from(target.clamp(0, farthest)).unwrap_or(0)
    };
    PixelRegion::new(
        shift(region.x, region.width, image[0], from[0], to[0]),
        shift(region.y, region.height, image[1], from[1], to[1]),
        region.width,
        region.height,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::pos2;

    const IMAGE: [u32; 2] = [64, 32];

    fn region() -> PixelRegion {
        PixelRegion::new(8, 8, 16, 8)
    }

    #[test]
    fn handles_sit_on_the_corners_and_the_sides() {
        let rect = Rect::from_min_max(pos2(0.0, 0.0), pos2(100.0, 50.0));
        let positions: Vec<Pos2> = handle_positions(rect).collect();

        assert_eq!(positions.len(), 8);
        assert!(positions.contains(&pos2(0.0, 0.0)));
        assert!(positions.contains(&pos2(50.0, 0.0)));
        assert!(positions.contains(&pos2(100.0, 25.0)));
        assert!(positions.contains(&pos2(100.0, 50.0)));
    }

    #[test]
    fn the_nearest_handle_within_reach_is_taken() {
        let rect = Rect::from_min_max(pos2(0.0, 0.0), pos2(100.0, 50.0));

        assert_eq!(
            handle_at(rect, pos2(98.0, 49.0)),
            Some(Handle::new(Edge::End, Edge::End))
        );
        assert_eq!(
            handle_at(rect, pos2(52.0, 2.0)),
            Some(Handle::new(Edge::Middle, Edge::Start))
        );
        assert_eq!(handle_at(rect, pos2(50.0, 25.0)), None);
    }

    #[test]
    fn corners_move_two_edges_and_sides_one() {
        let corner = Handle::new(Edge::End, Edge::End);
        let side = Handle::new(Edge::Start, Edge::Middle);

        assert_eq!(
            corner.resize(region(), [40, 20]),
            Some(PixelRegion::new(8, 8, 32, 12))
        );
        assert_eq!(
            side.resize(region(), [2, 30]),
            Some(PixelRegion::new(2, 8, 22, 8))
        );
    }

    #[test]
    fn an_edge_dragged_past_the_other_flips_the_slice() {
        let left = Handle::new(Edge::Start, Edge::Middle);

        assert_eq!(
            left.resize(region(), [30, 0]),
            Some(PixelRegion::new(24, 8, 6, 8))
        );
    }

    #[test]
    fn slices_are_not_resized_to_nothing() {
        let left = Handle::new(Edge::Start, Edge::Middle);

        assert_eq!(left.resize(region(), [24, 0]), None);
    }

    #[test]
    fn slices_move_as_far_as_the_pointer() {
        assert_eq!(
            moved(region(), [10, 10], [14, 12], IMAGE),
            PixelRegion::new(12, 10, 16, 8)
        );
        assert_eq!(
            moved(region(), [10, 10], [6, 9], IMAGE),
            PixelRegion::new(4, 7, 16, 8)
        );
    }

    #[test]
    fn moved_slices_stay_on_the_image() {
        assert_eq!(
            moved(region(), [10, 10], [64, 32], IMAGE),
            PixelRegion::new(48, 24, 16, 8)
        );
        assert_eq!(
            moved(region(), [10, 10], [0, 0], IMAGE),
            PixelRegion::new(0, 0, 16, 8)
        );
    }

    #[test]
    fn handles_show_which_way_they_resize() {
        assert_eq!(
            Handle::new(Edge::Start, Edge::Start).cursor(),
            egui::CursorIcon::ResizeNwSe
        );
        assert_eq!(
            Handle::new(Edge::End, Edge::Start).cursor(),
            egui::CursorIcon::ResizeNeSw
        );
        assert_eq!(
            Handle::new(Edge::Middle, Edge::End).cursor(),
            egui::CursorIcon::ResizeVertical
        );
        assert_eq!(
            Handle::new(Edge::End, Edge::Middle).cursor(),
            egui::CursorIcon::ResizeHorizontal
        );
    }
}
