//! “Grid…” and “Automatic…” of the slices tab (decision 88, part B2c): a
//! small window that cuts the whole image at once, by a grid of equal cells
//! or around each part of it that is seen, while the tab shows the slices
//! it would make. Applied, they replace the slices the image had, or are
//! added to them; the new names never take one already used.

use std::collections::HashSet;

use eframe::egui;
use star_engine::prelude::Image;
use star_engine::star_render::PixelRegion;
use star_engine::star_scene::{ImageSlice, SliceGrid, is_transparent, transparent_slices};

use crate::style::PROPERTY_SPACING;
use crate::texts;

/// The fewest columns and rows a grid of counts starts with.
const DEFAULT_COUNTS: [u32; 2] = [1, 1];
/// The smallest part “Automatic” keeps at first: every one.
const DEFAULT_SMALLEST_PART: u32 = 1;

/// How a grid's cells are given.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum GridBy {
    /// Each cell's width and height.
    CellSize,
    /// How many columns and rows fill the image.
    Counts,
}

/// The options of “Grid…”.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct GridOptions {
    by: GridBy,
    cell: [u32; 2],
    counts: [u32; 2],
    margin: [u32; 2],
    spacing: [u32; 2],
    /// Whether cells without a pixel seen are left out.
    skip_empty: bool,
}

/// How the image is cut.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Cutting {
    Grid(GridOptions),
    /// Around each part that is seen, leaving out those narrower or
    /// shorter than `smallest` pixels.
    Automatic {
        smallest: u32,
    },
}

/// What the buttons of the window asked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Choice {
    Stay,
    Apply,
    Cancel,
}

/// The window while it is open.
pub(super) struct Generator {
    cutting: Cutting,
    /// What the new slices are called, before their number.
    prefix: String,
    /// Whether the slices the image has stay, with the new ones after them.
    keep_current: bool,
    /// The image's pixels, to find what is seen.
    image: Image,
    /// The rectangles around the parts of the image that are seen, found
    /// once for “Automatic…”, which only filters them by size.
    parts: Vec<PixelRegion>,
    /// The rectangles the options cut, and the options they were cut with.
    preview: (Cutting, Vec<PixelRegion>),
}

impl Generator {
    /// “Grid…”, starting with cells `cell` pixels big.
    pub(super) fn grid(image: Image, prefix: String, cell: [u32; 2]) -> Self {
        let options = GridOptions {
            by: GridBy::CellSize,
            cell,
            counts: DEFAULT_COUNTS,
            margin: [0, 0],
            spacing: [0, 0],
            skip_empty: true,
        };
        Self::new(image, prefix, Cutting::Grid(options))
    }

    /// “Automatic…”.
    pub(super) fn automatic(image: Image, prefix: String) -> Self {
        let cutting = Cutting::Automatic {
            smallest: DEFAULT_SMALLEST_PART,
        };
        Self::new(image, prefix, cutting)
    }

    fn new(image: Image, prefix: String, cutting: Cutting) -> Self {
        let parts = match cutting {
            Cutting::Automatic { .. } => parts_seen(&image),
            Cutting::Grid(_) => Vec::new(),
        };
        let preview = (cutting, cut(&image, &parts, cutting));
        Self {
            cutting,
            prefix,
            keep_current: false,
            image,
            parts,
            preview,
        }
    }

    /// The rectangles the window would cut, to draw them.
    pub(super) fn preview(&self) -> &[PixelRegion] {
        &self.preview.1
    }

    /// The slices the image has once the window is applied to `current`.
    pub(super) fn apply(&self, current: &[ImageSlice]) -> Vec<ImageSlice> {
        let kept = if self.keep_current { current } else { &[] };
        let mut slices = kept.to_vec();
        slices.extend(named(self.preview(), self.prefix.trim(), kept));
        slices
    }

    /// Shows the window. Returns what its buttons asked; closing it is
    /// cancelling it.
    pub(super) fn show(&mut self, ctx: &egui::Context) -> Choice {
        let texts = texts::current();
        let title = match self.cutting {
            Cutting::Grid(_) => texts.cut_by_grid(),
            Cutting::Automatic { .. } => texts.cut_automatically(),
        };
        let mut open = true;
        let choice = egui::Window::new(title)
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| self.contents(ui))
            .and_then(|window| window.inner)
            .unwrap_or(Choice::Stay);
        if self.preview.0 != self.cutting {
            self.preview = (self.cutting, cut(&self.image, &self.parts, self.cutting));
        }
        if open { choice } else { Choice::Cancel }
    }

    fn contents(&mut self, ui: &mut egui::Ui) -> Choice {
        let texts = texts::current();
        let size = [self.image.width(), self.image.height()];
        egui::Grid::new("slice_generator")
            .num_columns(2)
            .spacing(PROPERTY_SPACING)
            .show(ui, |ui| {
                match &mut self.cutting {
                    Cutting::Grid(options) => grid_rows(ui, options, size),
                    Cutting::Automatic { smallest } => smallest_row(ui, smallest),
                }
                ui.label(texts.names_prefix())
                    .on_hover_text(texts.names_prefix_hint());
                ui.text_edit_singleline(&mut self.prefix);
                ui.end_row();
            });
        ui.checkbox(&mut self.keep_current, texts.keep_current_slices())
            .on_hover_text(texts.keep_current_slices_hint());
        ui.weak(texts.slices_made(self.preview().len()));
        ui.separator();
        let can_apply = !self.prefix.trim().is_empty() && !self.preview().is_empty();
        ui.horizontal(|ui| {
            if ui
                .add_enabled(can_apply, egui::Button::new(texts.apply()))
                .clicked()
            {
                Choice::Apply
            } else if ui.button(texts.cancel).clicked() {
                Choice::Cancel
            } else {
                Choice::Stay
            }
        })
        .inner
    }
}

/// The rows of “Grid…”: how the cells are given, their margin and
/// spacing, and whether empty ones are left out.
fn grid_rows(ui: &mut egui::Ui, options: &mut GridOptions, image: [u32; 2]) {
    let texts = texts::current();
    ui.label(texts.cut_grid_by());
    ui.horizontal(|ui| {
        ui.radio_value(&mut options.by, GridBy::CellSize, texts.cell_size());
        ui.radio_value(&mut options.by, GridBy::Counts, texts.columns_and_rows());
    });
    ui.end_row();
    match options.by {
        GridBy::CellSize => pair_row(ui, texts.cell_size(), &mut options.cell, 1, image),
        GridBy::Counts => pair_row(ui, texts.columns_and_rows(), &mut options.counts, 1, image),
    }
    pair_row(ui, texts.grid_margin(), &mut options.margin, 0, image);
    pair_row(ui, texts.grid_spacing(), &mut options.spacing, 0, image);
    ui.label(texts.skip_empty_cells())
        .on_hover_text(texts.skip_empty_cells_hint());
    ui.checkbox(&mut options.skip_empty, "");
    ui.end_row();
}

/// The row of “Automatic…”: the smallest part kept.
fn smallest_row(ui: &mut egui::Ui, smallest: &mut u32) {
    let texts = texts::current();
    ui.label(texts.smallest_part())
        .on_hover_text(texts.smallest_part_hint());
    ui.add(egui::DragValue::new(smallest).range(1..=u32::MAX));
    ui.end_row();
}

/// Two whole numbers side by side, from `lowest` to the image's sides.
fn pair_row(ui: &mut egui::Ui, name: &str, values: &mut [u32; 2], lowest: u32, image: [u32; 2]) {
    ui.label(name);
    ui.horizontal(|ui| {
        for (value, side) in values.iter_mut().zip(image) {
            ui.add(egui::DragValue::new(value).range(lowest..=side.max(lowest)));
        }
    });
    ui.end_row();
}

/// The rectangles around the parts of `image` that are seen.
fn parts_seen(image: &Image) -> Vec<PixelRegion> {
    transparent_slices(image, "")
        .into_iter()
        .map(|slice| slice.region)
        .collect()
}

/// The rectangles `cutting` cuts `image` into; `parts` are those around
/// what is seen of it, for an automatic cut.
fn cut(image: &Image, parts: &[PixelRegion], cutting: Cutting) -> Vec<PixelRegion> {
    let size = [image.width(), image.height()];
    match cutting {
        Cutting::Grid(options) => {
            let grid = match options.by {
                GridBy::CellSize => Some(SliceGrid {
                    cell: options.cell,
                    margin: options.margin,
                    spacing: options.spacing,
                }),
                GridBy::Counts => {
                    SliceGrid::of_counts(size, options.counts, options.margin, options.spacing)
                }
            };
            let mut cells = grid.map(|grid| grid.cells(size)).unwrap_or_default();
            if options.skip_empty {
                cells.retain(|cell| !is_transparent(image, *cell));
            }
            cells
        }
        Cutting::Automatic { smallest } => parts
            .iter()
            .copied()
            .filter(|region| region.width >= smallest && region.height >= smallest)
            .collect(),
    }
}

/// Slices of `regions` named `prefix` and a number, `coin_0`, `coin_1`…,
/// skipping the names `taken` already uses.
fn named(regions: &[PixelRegion], prefix: &str, taken: &[ImageSlice]) -> Vec<ImageSlice> {
    let used: HashSet<&str> = taken.iter().map(|slice| slice.name.as_str()).collect();
    // Of these numbers, at most one per slice taken is used: the rest are
    // enough for every region.
    let free_names = (0..=regions.len() + taken.len())
        .map(|number| format!("{prefix}_{number}"))
        .filter(|name| !used.contains(name.as_str()));
    regions
        .iter()
        .zip(free_names)
        .map(|(region, name)| ImageSlice::new(name, *region))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const SEEN: [u8; 4] = [255, 255, 255, 255];
    const CLEAR: [u8; 4] = [0, 0, 0, 0];

    /// A 4×2 image whose left half is seen and right half is clear.
    fn half_seen() -> Image {
        let row = [SEEN, SEEN, CLEAR, CLEAR].concat();
        Image::from_rgba8(4, 2, [row.clone(), row].concat()).unwrap()
    }

    fn grid(cell: [u32; 2], skip_empty: bool) -> Cutting {
        Cutting::Grid(GridOptions {
            by: GridBy::CellSize,
            cell,
            counts: DEFAULT_COUNTS,
            margin: [0, 0],
            spacing: [0, 0],
            skip_empty,
        })
    }

    #[test]
    fn grids_leave_out_empty_cells_when_asked() {
        let image = half_seen();

        assert_eq!(cut(&image, &[], grid([2, 2], false)).len(), 2);
        assert_eq!(
            cut(&image, &[], grid([2, 2], true)),
            [PixelRegion::new(0, 0, 2, 2)]
        );
    }

    #[test]
    fn grids_of_counts_fill_the_image() {
        let cutting = Cutting::Grid(GridOptions {
            by: GridBy::Counts,
            cell: [1, 1],
            counts: [4, 1],
            margin: [0, 0],
            spacing: [0, 0],
            skip_empty: false,
        });

        assert_eq!(cut(&half_seen(), &[], cutting).len(), 4);
    }

    #[test]
    fn automatic_cuts_leave_out_parts_too_small() {
        let image = half_seen();
        let parts = parts_seen(&image);

        assert_eq!(
            cut(&image, &parts, Cutting::Automatic { smallest: 1 }),
            [PixelRegion::new(0, 0, 2, 2)]
        );
        assert_eq!(cut(&image, &parts, Cutting::Automatic { smallest: 3 }), []);
    }

    #[test]
    fn new_names_skip_those_taken() {
        let regions = [PixelRegion::new(0, 0, 1, 1), PixelRegion::new(1, 0, 1, 1)];
        let taken = [ImageSlice::new("coin_0", PixelRegion::new(0, 0, 4, 4))];

        let names: Vec<String> = named(&regions, "coin", &taken)
            .into_iter()
            .map(|slice| slice.name)
            .collect();

        assert_eq!(names, ["coin_1", "coin_2"]);
    }

    #[test]
    fn applying_replaces_or_keeps_the_current_slices() {
        let current = [ImageSlice::new("coin_0", PixelRegion::new(3, 0, 1, 1))];
        let mut generator = Generator::grid(half_seen(), "coin".to_owned(), [2, 2]);

        let replaced = generator.apply(&current);
        assert_eq!(
            replaced,
            [ImageSlice::new("coin_0", PixelRegion::new(0, 0, 2, 2))]
        );

        generator.keep_current = true;
        let kept = generator.apply(&current);
        assert_eq!(kept.len(), 2);
        assert_eq!(kept[0], current[0]);
        assert_eq!(kept[1].name, "coin_1");
    }
}
