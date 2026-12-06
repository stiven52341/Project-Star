//! Undo and redo of the painting mode (decision 88, part C3): each stroke
//! is one step, kept as the rectangle of pixels it changed, before and
//! after, so steps cost what they changed and not the whole image.

use star_engine::star_core::{Image, Rgba8};
use star_engine::star_render::PixelRegion;

/// How many strokes can be undone; older ones are forgotten.
const MAXIMUM_STEPS: usize = 100;

/// The pixels a stroke changed: the rectangle around them, as it was
/// before and after, row by row.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Patch {
    region: PixelRegion,
    before: Vec<Rgba8>,
    after: Vec<Rgba8>,
    /// The number that tells this state of the image apart, to know
    /// whether it is back to how it was saved.
    revision: u64,
}

/// What can be undone and redone in one image.
#[derive(Debug, Default)]
pub(super) struct PaintHistory {
    /// Strokes done, the newest last.
    past: Vec<Patch>,
    /// Strokes undone, the one undone last at the end.
    future: Vec<Patch>,
    /// The revision the next stroke takes.
    next_revision: u64,
    /// The revision of the image as it was read or last saved.
    saved_revision: u64,
}

impl PaintHistory {
    /// Keeps the stroke that turned `before` into `after` (two versions of
    /// the same image), if it changed a pixel; strokes undone are
    /// forgotten.
    pub(super) fn record(&mut self, before: &Image, after: &Image) {
        let Some(region) = changed_region(before, after) else {
            return;
        };
        self.next_revision += 1;
        self.past.push(Patch {
            region,
            before: pixels_of(before, region),
            after: pixels_of(after, region),
            revision: self.next_revision,
        });
        if self.past.len() > MAXIMUM_STEPS {
            self.past.remove(0);
        }
        self.future.clear();
    }

    pub(super) fn can_undo(&self) -> bool {
        !self.past.is_empty()
    }

    pub(super) fn can_redo(&self) -> bool {
        !self.future.is_empty()
    }

    /// Puts back on `image` the pixels of the last stroke as they were.
    /// Returns whether there was one.
    pub(super) fn undo(&mut self, image: &mut Image) -> bool {
        let Some(patch) = self.past.pop() else {
            return false;
        };
        paint_pixels(image, patch.region, &patch.before);
        self.future.push(patch);
        true
    }

    /// Paints again on `image` the last stroke undone. Returns whether
    /// there was one.
    pub(super) fn redo(&mut self, image: &mut Image) -> bool {
        let Some(patch) = self.future.pop() else {
            return false;
        };
        paint_pixels(image, patch.region, &patch.after);
        self.past.push(patch);
        true
    }

    /// Notes that the image is saved as it is now.
    pub(super) fn mark_saved(&mut self) {
        self.saved_revision = self.revision();
    }

    /// Whether the image differs from how it was read or last saved.
    pub(super) fn is_unsaved(&self) -> bool {
        self.revision() != self.saved_revision
    }

    /// The revision of the image as it is now: that of its last stroke,
    /// or 0 if none is left to undo.
    fn revision(&self) -> u64 {
        self.past.last().map_or(0, |patch| patch.revision)
    }
}

/// The smallest rectangle around the pixels that differ between two
/// versions of an image; `None` if none does (or their sizes differ).
fn changed_region(before: &Image, after: &Image) -> Option<PixelRegion> {
    if (before.width(), before.height()) != (after.width(), after.height()) {
        return None;
    }
    let mut bounds: Option<[u32; 4]> = None;
    for y in 0..before.height() {
        for x in 0..before.width() {
            if before.pixel(x, y) != after.pixel(x, y) {
                let [left, top, right, bottom] = bounds.get_or_insert([x, y, x, y]);
                *left = (*left).min(x);
                *top = (*top).min(y);
                *right = (*right).max(x);
                *bottom = (*bottom).max(y);
            }
        }
    }
    let [left, top, right, bottom] = bounds?;
    Some(PixelRegion::new(
        left,
        top,
        right - left + 1,
        bottom - top + 1,
    ))
}

/// The points of `region`, row by row.
fn points(region: PixelRegion) -> impl Iterator<Item = [u32; 2]> {
    (region.y..region.y + region.height)
        .flat_map(move |y| (region.x..region.x + region.width).map(move |x| [x, y]))
}

/// The pixels of `region` of `image`, row by row.
fn pixels_of(image: &Image, region: PixelRegion) -> Vec<Rgba8> {
    points(region)
        .map(|[x, y]| image.pixel(x, y).unwrap_or_default())
        .collect()
}

/// Paints `pixels` (row by row) over `region` of `image`.
fn paint_pixels(image: &mut Image, region: PixelRegion, pixels: &[Rgba8]) {
    for ([x, y], &color) in points(region).zip(pixels) {
        image.set_pixel(x, y, color);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const INK: Rgba8 = [10, 20, 30, 255];

    fn blank() -> Image {
        Image::from_rgba8(4, 3, vec![0; 4 * 3 * 4]).unwrap()
    }

    /// `image` with `points` painted with `INK`.
    fn painted(image: &Image, points: &[[u32; 2]]) -> Image {
        let mut copy = image.clone();
        for &[x, y] in points {
            copy.set_pixel(x, y, INK);
        }
        copy
    }

    #[test]
    fn strokes_keep_only_the_rectangle_they_changed() {
        let before = blank();
        let after = painted(&before, &[[1, 0], [2, 1]]);

        assert_eq!(
            changed_region(&before, &after),
            Some(PixelRegion::new(1, 0, 2, 2))
        );
        assert_eq!(changed_region(&before, &before), None);
    }

    #[test]
    fn undo_and_redo_go_one_stroke_at_a_time() {
        let mut history = PaintHistory::default();
        let first = painted(&blank(), &[[0, 0]]);
        let second = painted(&first, &[[3, 2]]);
        history.record(&blank(), &first);
        history.record(&first, &second);
        let mut image = second.clone();

        assert!(history.undo(&mut image));
        assert_eq!(image, first);
        assert!(history.undo(&mut image));
        assert_eq!(image, blank());
        assert!(!history.undo(&mut image));
        assert!(history.redo(&mut image));
        assert_eq!(image, first);
        assert!(history.redo(&mut image));
        assert_eq!(image, second);
        assert!(!history.can_redo());
    }

    #[test]
    fn a_new_stroke_forgets_the_strokes_undone() {
        let mut history = PaintHistory::default();
        let first = painted(&blank(), &[[0, 0]]);
        history.record(&blank(), &first);
        let mut image = first.clone();
        history.undo(&mut image);

        history.record(&image, &painted(&image, &[[1, 1]]));

        assert!(!history.can_redo());
        assert!(history.can_undo());
    }

    #[test]
    fn strokes_that_change_nothing_are_not_steps() {
        let mut history = PaintHistory::default();

        history.record(&blank(), &blank());

        assert!(!history.can_undo());
        assert!(!history.is_unsaved());
    }

    #[test]
    fn undoing_back_to_what_was_saved_leaves_nothing_to_save() {
        let mut history = PaintHistory::default();
        let first = painted(&blank(), &[[0, 0]]);
        let second = painted(&first, &[[1, 0]]);
        history.record(&blank(), &first);
        history.mark_saved();
        history.record(&first, &second);
        let mut image = second;
        assert!(history.is_unsaved());

        history.undo(&mut image);
        assert!(!history.is_unsaved());
        history.undo(&mut image);
        assert!(history.is_unsaved());
    }

    #[test]
    fn only_the_newest_strokes_are_kept() {
        let mut history = PaintHistory::default();
        let mut image = blank();
        for step in 0..=MAXIMUM_STEPS {
            let color = [u8::try_from(step % 255).unwrap() + 1, 0, 0, 255];
            let mut next = image.clone();
            next.set_pixel(0, 0, color);
            history.record(&image, &next);
            image = next;
        }

        assert_eq!(history.past.len(), MAXIMUM_STEPS);
    }
}
