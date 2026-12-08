//! Slices of an image (decision 88, part B): named rectangles of any size
//! cut from it, kept in its settings, which sprites and clips name. They
//! are cut by hand, by a grid of equal cells, or around the parts of the
//! image that are not transparent.

use star_core::Image;
use star_render::PixelRegion;

/// Bytes of one pixel of an [`Image`]: red, green, blue and alpha.
const BYTES_PER_PIXEL: usize = 4;
/// Where a pixel's alpha is among its bytes.
const ALPHA_BYTE: usize = 3;

/// A named rectangle of an image.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageSlice {
    /// What sprites and clips call it by (`"coin"`).
    pub name: String,
    /// Where it is, in pixels of the image.
    pub region: PixelRegion,
}

impl ImageSlice {
    /// The slice `name` at `region`.
    #[must_use]
    pub fn new(name: impl Into<String>, region: PixelRegion) -> Self {
        Self {
            name: name.into(),
            region,
        }
    }
}

/// A grid of equal cells over an image, as sprite sheets are drawn: cells
/// `cell` pixels big, the first `margin` pixels from the image's top-left
/// corner, with `spacing` pixels between them. Each pair is across, then
/// down.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SliceGrid {
    /// Width and height of a cell, in pixels.
    pub cell: [u32; 2],
    /// Pixels from the image's left and top sides to the first cell.
    pub margin: [u32; 2],
    /// Pixels between two cells side by side, and one above the other.
    pub spacing: [u32; 2],
}

impl SliceGrid {
    /// The grid of `counts` columns and rows that fills an image of
    /// `image` pixels, with the same margin on every side; `None` if they
    /// leave no pixels to its cells.
    #[must_use]
    pub fn of_counts(
        image: [u32; 2],
        counts: [u32; 2],
        margin: [u32; 2],
        spacing: [u32; 2],
    ) -> Option<Self> {
        let side = |axis: usize| {
            let count = counts[axis];
            let gaps = spacing[axis].checked_mul(count.checked_sub(1)?)?;
            let used = margin[axis].checked_mul(2)?.checked_add(gaps)?;
            let cell = image[axis].checked_sub(used)? / count;
            (cell > 0).then_some(cell)
        };
        Some(Self {
            cell: [side(0)?, side(1)?],
            margin,
            spacing,
        })
    }

    /// The cells of the grid that fit whole in an image of `image` pixels,
    /// row by row from the top-left one.
    #[must_use]
    pub fn cells(self, image: [u32; 2]) -> Vec<PixelRegion> {
        let starts = |axis: usize| {
            let (cell, margin) = (self.cell[axis], self.margin[axis]);
            let step = cell.saturating_add(self.spacing[axis]);
            (0..)
                .map(move |index: u32| margin.saturating_add(step.saturating_mul(index)))
                .take_while(move |&start| {
                    cell > 0
                        && start
                            .checked_add(cell)
                            .is_some_and(|end| end <= image[axis])
                })
        };
        let columns: Vec<u32> = starts(0).collect();
        starts(1)
            .flat_map(|y| {
                columns
                    .iter()
                    .map(move |&x| PixelRegion::new(x, y, self.cell[0], self.cell[1]))
            })
            .collect()
    }
}

/// The slices of the cells of `grid` over an image of `image` pixels,
/// named `prefix` and their number: `hero_0`, `hero_1`…
#[must_use]
pub fn grid_slices(image: [u32; 2], grid: SliceGrid, prefix: &str) -> Vec<ImageSlice> {
    named(grid.cells(image), prefix)
}

/// A slice around each part of `image` that is not transparent: pixels
/// that are not fully transparent and touch each other, also by a corner,
/// make one part. They are named `prefix` and their number, from the top
/// part to the bottom one, and from left to right when they start at the
/// same height.
#[must_use]
pub fn transparent_slices(image: &Image, prefix: &str) -> Vec<ImageSlice> {
    let mut parts = OpaqueParts::of(image).bounds();
    parts.sort_by_key(|region| (region.y, region.x));
    named(parts, prefix)
}

/// Whether every pixel of `region` of `image` is fully transparent, as
/// the empty cells of a sheet are. The part of `region` outside the image
/// counts as transparent.
#[must_use]
pub fn is_transparent(image: &Image, region: PixelRegion) -> bool {
    let to_index = |value: u32| usize::try_from(value).unwrap_or(usize::MAX);
    let width = to_index(image.width());
    let height = to_index(image.height());
    let left = to_index(region.x).min(width);
    let right = to_index(region.x.saturating_add(region.width)).min(width);
    let top = to_index(region.y).min(height);
    let bottom = to_index(region.y.saturating_add(region.height)).min(height);
    let row_bytes = width * BYTES_PER_PIXEL;
    (top..bottom).all(|row| {
        let start = row * row_bytes;
        let bytes = start + left * BYTES_PER_PIXEL..start + right * BYTES_PER_PIXEL;
        image.pixels().get(bytes).is_none_or(|pixels| {
            pixels
                .as_chunks::<BYTES_PER_PIXEL>()
                .0
                .iter()
                .all(|pixel| pixel[ALPHA_BYTE] == 0)
        })
    })
}

fn named(regions: Vec<PixelRegion>, prefix: &str) -> Vec<ImageSlice> {
    regions
        .into_iter()
        .enumerate()
        .map(|(index, region)| ImageSlice::new(format!("{prefix}_{index}"), region))
        .collect()
}

/// Which pixels of an image are seen, to find the parts they make.
struct OpaqueParts {
    width: usize,
    height: usize,
    /// Whether each pixel, row by row, is seen and not yet in a part.
    left: Vec<bool>,
}

impl OpaqueParts {
    fn of(image: &Image) -> Self {
        let left = image
            .pixels()
            .as_chunks::<BYTES_PER_PIXEL>()
            .0
            .iter()
            .map(|pixel| pixel[ALPHA_BYTE] > 0)
            .collect();
        Self {
            width: usize::try_from(image.width()).unwrap_or(0),
            height: usize::try_from(image.height()).unwrap_or(0),
            left,
        }
    }

    /// The rectangle around every part, in the order their first pixel
    /// is met.
    fn bounds(mut self) -> Vec<PixelRegion> {
        let mut parts = Vec::new();
        for start in 0..self.left.len() {
            if self.left[start] {
                parts.push(self.take_part(start));
            }
        }
        parts
    }

    /// Takes the part of the pixel at `start` out of what is left, and
    /// gives the rectangle around it.
    fn take_part(&mut self, start: usize) -> PixelRegion {
        let (mut left, mut top) = (usize::MAX, usize::MAX);
        let (mut right, mut bottom) = (0, 0);
        self.left[start] = false;
        let mut pending = vec![start];
        while let Some(pixel) = pending.pop() {
            let (x, y) = (pixel % self.width, pixel / self.width);
            (left, top) = (left.min(x), top.min(y));
            (right, bottom) = (right.max(x), bottom.max(y));
            for neighbour in self.neighbours(x, y) {
                if self.left[neighbour] {
                    self.left[neighbour] = false;
                    pending.push(neighbour);
                }
            }
        }
        let pixels = |value: usize| u32::try_from(value).unwrap_or(u32::MAX);
        PixelRegion::new(
            pixels(left),
            pixels(top),
            pixels(right - left + 1),
            pixels(bottom - top + 1),
        )
    }

    /// The pixels around the one at `x`, `y`, inside the image.
    fn neighbours(&self, x: usize, y: usize) -> impl Iterator<Item = usize> + use<> {
        let (width, height) = (self.width, self.height);
        let across = x.saturating_sub(1)..=(x + 1).min(width - 1);
        let down = y.saturating_sub(1)..=(y + 1).min(height - 1);
        down.flat_map(move |row| across.clone().map(move |column| row * width + column))
            .filter(move |&pixel| pixel != y * width + x)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SEEN: [u8; 4] = [255, 255, 255, 255];
    const CLEAR: [u8; 4] = [0, 0, 0, 0];

    /// An image drawn with `#` for pixels seen and `.` for transparent
    /// ones, a row per line.
    fn drawn(rows: &[&str]) -> Image {
        let pixels: Vec<u8> = rows
            .iter()
            .flat_map(|row| row.chars())
            .flat_map(|pixel| if pixel == '#' { SEEN } else { CLEAR })
            .collect();
        let width = u32::try_from(rows[0].len()).unwrap();
        let height = u32::try_from(rows.len()).unwrap();
        Image::from_rgba8(width, height, pixels).unwrap()
    }

    fn regions(slices: &[ImageSlice]) -> Vec<PixelRegion> {
        slices.iter().map(|slice| slice.region).collect()
    }

    #[test]
    fn grids_cut_cells_row_by_row() {
        let grid = SliceGrid {
            cell: [16, 16],
            margin: [0, 0],
            spacing: [0, 0],
        };

        let slices = grid_slices([32, 32], grid, "hero");

        assert_eq!(slices.len(), 4);
        assert_eq!(
            slices[1],
            ImageSlice::new("hero_1", PixelRegion::new(16, 0, 16, 16))
        );
        assert_eq!(slices[2].region, PixelRegion::new(0, 16, 16, 16));
    }

    #[test]
    fn grids_leave_their_margin_and_spacing() {
        let grid = SliceGrid {
            cell: [8, 8],
            margin: [1, 2],
            spacing: [2, 1],
        };

        let cells = grid.cells([20, 20]);

        assert_eq!(
            cells,
            [
                PixelRegion::new(1, 2, 8, 8),
                PixelRegion::new(11, 2, 8, 8),
                PixelRegion::new(1, 11, 8, 8),
                PixelRegion::new(11, 11, 8, 8),
            ]
        );
    }

    #[test]
    fn grids_without_cells_cut_nothing() {
        let empty = SliceGrid {
            cell: [0, 16],
            margin: [0, 0],
            spacing: [0, 0],
        };
        let too_big = SliceGrid {
            cell: [64, 64],
            ..empty
        };

        assert_eq!(empty.cells([32, 32]), []);
        assert_eq!(too_big.cells([32, 32]), []);
    }

    #[test]
    fn grids_of_counts_fill_the_image() {
        let grid = SliceGrid::of_counts([64, 32], [4, 2], [0, 0], [0, 0]).unwrap();
        assert_eq!(grid.cell, [16, 16]);

        let spaced = SliceGrid::of_counts([34, 16], [2, 1], [1, 0], [2, 0]).unwrap();
        assert_eq!(spaced.cell, [15, 16]);
        assert_eq!(spaced.cells([34, 16]).len(), 2);
    }

    #[test]
    fn counts_that_leave_no_pixels_make_no_grid() {
        assert_eq!(SliceGrid::of_counts([4, 4], [8, 1], [0, 0], [0, 0]), None);
        assert_eq!(SliceGrid::of_counts([4, 4], [0, 1], [0, 0], [0, 0]), None);
        assert_eq!(SliceGrid::of_counts([4, 4], [1, 1], [3, 0], [0, 0]), None);
    }

    #[test]
    fn regions_without_a_pixel_seen_are_transparent() {
        let image = drawn(&[
            "##..", //
            "##..", //
            "....", //
            "...#", //
        ]);

        assert!(is_transparent(&image, PixelRegion::new(2, 0, 2, 2)));
        assert!(is_transparent(&image, PixelRegion::new(0, 2, 2, 2)));
        assert!(!is_transparent(&image, PixelRegion::new(0, 0, 2, 2)));
        assert!(!is_transparent(&image, PixelRegion::new(2, 2, 2, 2)));
    }

    #[test]
    fn regions_outside_the_image_are_transparent() {
        let image = drawn(&["#."]);

        assert!(is_transparent(&image, PixelRegion::new(1, 0, 8, 8)));
        assert!(is_transparent(&image, PixelRegion::new(5, 5, 2, 2)));
        assert!(!is_transparent(&image, PixelRegion::new(0, 0, 9, 9)));
    }

    #[test]
    fn parts_that_are_seen_become_slices() {
        let image = drawn(&[
            "##....", //
            "##..#.", //
            "....##", //
            "#.....", //
        ]);

        let slices = transparent_slices(&image, "items");

        assert_eq!(
            regions(&slices),
            [
                PixelRegion::new(0, 0, 2, 2),
                PixelRegion::new(4, 1, 2, 2),
                PixelRegion::new(0, 3, 1, 1),
            ]
        );
        assert_eq!(slices[2].name, "items_2");
    }

    #[test]
    fn pixels_touching_by_a_corner_are_one_part() {
        let image = drawn(&[
            "#..", //
            ".#.", //
            "..#", //
        ]);

        let slices = transparent_slices(&image, "line");

        assert_eq!(regions(&slices), [PixelRegion::new(0, 0, 3, 3)]);
    }

    #[test]
    fn parts_starting_at_the_same_height_go_left_to_right() {
        let image = drawn(&[
            "#.#", //
            "#.#", //
            "..#", //
        ]);

        let slices = transparent_slices(&image, "bars");

        assert_eq!(
            regions(&slices),
            [PixelRegion::new(0, 0, 1, 2), PixelRegion::new(2, 0, 1, 3)]
        );
    }

    #[test]
    fn transparent_images_have_no_parts() {
        assert_eq!(transparent_slices(&drawn(&["...", "..."]), "none"), []);
    }
}
