//! The brush of the painting mode (decision 88, part C): which pixels a
//! stroke paints. Points are whole pixels and may be outside the image (a
//! brush may reach past its edges); only the pixels inside are painted.

use star_engine::star_core::{Image, Rgba8};

/// The widest the brush gets, in pixels.
pub(super) const MAX_BRUSH: u32 = 16;

/// A pixel of the image, counted from its top-left corner; outside it if
/// negative or past its size.
pub(super) type PixelPoint = [i64; 2];

/// The first pixel of a brush `size` pixels wide on `center`: the brush is
/// a square, with its extra pixel (for even sizes) after the center.
#[must_use]
pub(super) fn brush_start(center: PixelPoint, size: u32) -> PixelPoint {
    let before = i64::from(size.saturating_sub(1) / 2);
    [center[0] - before, center[1] - before]
}

/// Paints the brush `size` pixels wide (at least 1) on `center` with
/// `color`. Returns whether a pixel changed.
pub(super) fn stamp(image: &mut Image, center: PixelPoint, size: u32, color: Rgba8) -> bool {
    let [left, top] = brush_start(center, size);
    let reach = i64::from(size.max(1));
    let mut changed = false;
    for y in top..top + reach {
        for x in left..left + reach {
            changed |= paint_pixel(image, [x, y], color);
        }
    }
    changed
}

/// Paints the line from `from` to `to` (both included) with the brush, so
/// a quick stroke has no gaps. Returns whether a pixel changed.
pub(super) fn paint_line(
    image: &mut Image,
    from: PixelPoint,
    to: PixelPoint,
    size: u32,
    color: Rgba8,
) -> bool {
    let mut changed = false;
    for point in line(from, to) {
        changed |= stamp(image, point, size, color);
    }
    changed
}

/// Paints one pixel if it is in the image and not of `color` yet. Returns
/// whether it changed.
fn paint_pixel(image: &mut Image, [x, y]: PixelPoint, color: Rgba8) -> bool {
    let (Ok(x), Ok(y)) = (u32::try_from(x), u32::try_from(y)) else {
        return false;
    };
    image.pixel(x, y).is_some_and(|old| old != color) && image.set_pixel(x, y, color)
}

/// The pixels from `from` to `to`, both included, each touching the one
/// before (Bresenham's line).
fn line(from: PixelPoint, to: PixelPoint) -> Vec<PixelPoint> {
    let [mut x, mut y] = from;
    let (across, down) = ((to[0] - x).abs(), -(to[1] - y).abs());
    let (step_x, step_y) = ((to[0] - x).signum(), (to[1] - y).signum());
    let mut error = across + down;
    let mut points = Vec::new();
    loop {
        points.push([x, y]);
        if [x, y] == to {
            return points;
        }
        let doubled = 2 * error;
        if doubled >= down {
            error += down;
            x += step_x;
        }
        if doubled <= across {
            error += across;
            y += step_y;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const INK: Rgba8 = [10, 20, 30, 255];
    const CLEAR: Rgba8 = [0; 4];

    fn blank(width: u32, height: u32) -> Image {
        Image::from_rgba8(width, height, vec![0; (width * height * 4) as usize]).unwrap()
    }

    /// The pixels of `image` painted with `INK`, row by row.
    fn inked(image: &Image) -> Vec<[u32; 2]> {
        (0..image.height())
            .flat_map(|y| (0..image.width()).map(move |x| [x, y]))
            .filter(|&[x, y]| image.pixel(x, y) == Some(INK))
            .collect()
    }

    #[test]
    fn brushes_are_squares_around_their_center() {
        let mut image = blank(5, 5);

        assert!(stamp(&mut image, [2, 2], 3, INK));

        let square: Vec<[u32; 2]> = (1..4).flat_map(|y| (1..4).map(move |x| [x, y])).collect();
        assert_eq!(inked(&image), square);
        assert_eq!(brush_start([2, 2], 1), [2, 2]);
        assert_eq!(brush_start([2, 2], 4), [1, 1]);
    }

    #[test]
    fn brushes_past_the_edges_paint_what_is_inside() {
        let mut image = blank(2, 2);

        assert!(stamp(&mut image, [0, 0], 3, INK));
        assert!(!stamp(&mut image, [-5, 9], 3, INK));

        assert_eq!(inked(&image), [[0, 0], [1, 0], [0, 1], [1, 1]]);
    }

    #[test]
    fn painting_a_pixel_its_own_color_changes_nothing() {
        let mut image = blank(2, 1);

        assert!(stamp(&mut image, [0, 0], 1, INK));
        assert!(!stamp(&mut image, [0, 0], 1, INK));
        assert!(stamp(&mut image, [0, 0], 1, CLEAR));
        assert_eq!(inked(&image), Vec::<[u32; 2]>::new());
    }

    #[test]
    fn lines_have_no_gaps_in_any_direction() {
        for (from, to) in [
            ([0, 0], [7, 3]),
            ([7, 3], [0, 0]),
            ([3, 0], [0, 7]),
            ([2, 2], [2, 2]),
        ] {
            let points = line(from, to);

            assert_eq!(points.first(), Some(&from));
            assert_eq!(points.last(), Some(&to));
            for pair in points.windows(2) {
                let [a, b] = [pair[0], pair[1]];
                assert!(
                    (a[0] - b[0]).abs() <= 1 && (a[1] - b[1]).abs() <= 1,
                    "{a:?} {b:?}"
                );
            }
        }
    }

    #[test]
    fn strokes_paint_every_pixel_between_their_points() {
        let mut image = blank(6, 1);

        assert!(paint_line(&mut image, [0, 0], [5, 0], 1, INK));

        assert_eq!(inked(&image).len(), 6);
    }
}
