//! The fill of the painting mode (decision 88, part C4): the pixels that
//! touch the one clicked, side by side, and have exactly its color, take
//! another one, as far as they go.

use star_engine::star_core::{Image, Rgba8};

/// Paints with `color` the pixel at `start` and every pixel of its color
/// joined to it through its sides (not its corners). Returns whether a
/// pixel changed: none does outside the image or on a pixel of `color`.
pub(super) fn flood_fill(image: &mut Image, start: [u32; 2], color: Rgba8) -> bool {
    let Some(target) = image.pixel(start[0], start[1]) else {
        return false;
    };
    if target == color {
        return false;
    }
    let mut pending = vec![start];
    while let Some([x, y]) = pending.pop() {
        if image.pixel(x, y) != Some(target) {
            continue;
        }
        image.set_pixel(x, y, color);
        pending.extend(neighbours([x, y]));
    }
    true
}

/// The pixels beside `point` on its four sides; those past the image's
/// top or left side are left out, and `Image::pixel` leaves out the rest.
fn neighbours([x, y]: [u32; 2]) -> impl Iterator<Item = [u32; 2]> {
    [
        x.checked_sub(1).map(|left| [left, y]),
        x.checked_add(1).map(|right| [right, y]),
        y.checked_sub(1).map(|up| [x, up]),
        y.checked_add(1).map(|down| [x, down]),
    ]
    .into_iter()
    .flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    const WALL: Rgba8 = [0, 0, 0, 255];
    const PAINT: Rgba8 = [200, 10, 10, 255];

    /// A 5 x 3 image, clear but for a wall down its middle column, with a
    /// gap in the bottom row only if `gap`.
    fn walled(gap: bool) -> Image {
        let mut image = Image::from_rgba8(5, 3, vec![0; 5 * 3 * 4]).unwrap();
        for y in 0..3 {
            if !(gap && y == 2) {
                image.set_pixel(2, y, WALL);
            }
        }
        image
    }

    fn painted(image: &Image) -> usize {
        (0..image.height())
            .flat_map(|y| (0..image.width()).map(move |x| [x, y]))
            .filter(|&[x, y]| image.pixel(x, y) == Some(PAINT))
            .count()
    }

    #[test]
    fn fills_stop_at_other_colors() {
        let mut image = walled(false);

        assert!(flood_fill(&mut image, [0, 0], PAINT));

        assert_eq!(painted(&image), 6);
        assert_eq!(image.pixel(4, 0), Some([0; 4]));
        assert_eq!(image.pixel(2, 1), Some(WALL));
    }

    #[test]
    fn fills_go_through_gaps_but_not_corners() {
        let mut through_gap = walled(true);
        assert!(flood_fill(&mut through_gap, [0, 0], PAINT));
        assert_eq!(painted(&through_gap), 13);

        // Two clear pixels touching only by their corners stay apart.
        let mut diagonal = Image::from_rgba8(2, 2, [WALL, [0; 4], [0; 4], WALL].concat()).unwrap();
        assert!(flood_fill(&mut diagonal, [1, 0], PAINT));
        assert_eq!(diagonal.pixel(0, 1), Some([0; 4]));
    }

    #[test]
    fn filling_with_the_same_color_or_outside_changes_nothing() {
        let mut image = walled(false);

        assert!(!flood_fill(&mut image, [2, 0], WALL));
        assert!(!flood_fill(&mut image, [9, 9], PAINT));

        assert_eq!(image, walled(false));
    }
}
