//! The tab of an image (decision 88), in two modes. Slices (part B2): its
//! named rectangles, kept in the settings file beside it, cut, moved and
//! resized by dragging on the image (snapped to pixels or to cells) and
//! listed in the inspector, where they are renamed, edited by their
//! numbers and deleted; “Grid…” and “Automatic…” cut the whole image at
//! once. Painting (part C): its pixels, painted with a pencil and an
//! eraser. Saved like the other tabs, with “Save”: the slices to the
//! settings, the pixels to the image; sprites follow both once saved.

mod brush;
mod canvas;
mod fill;
mod generator;
mod handles;
mod paint_history;
mod painting;

use std::path::{Path, PathBuf};

use eframe::egui;
use star_engine::prelude::{AssetFolder, AssetPath};
use star_engine::star_core::Image;
use star_engine::star_render::PixelRegion;
use star_engine::star_scene::{ImageSettings, ImageSlice, validate_slices};

use self::canvas::{Dragged, SliceDragging, paint_preview, paint_slices};
use self::generator::{Choice, Generator};
use self::painting::Painting;
use crate::image_canvas::{ImageCanvas, Snapping, image_size, pixel_under_pointer_label, slice_at};
use crate::image_settings_file::update_image_settings;
use crate::image_texture::{color_image, load_image_texture};
use crate::style::{ERROR_COLOR, PROPERTY_SPACING};
use crate::texts;
use crate::undo::Undoable;

/// Names new slices get: `slice1`, `slice2`…
const NEW_SLICE_PREFIX: &str = "slice";
/// The cells snapping starts with: a common size of pixel-art tiles.
const DEFAULT_CELL: [u32; 2] = [16, 16];
/// The shortest the image's canvas gets, in points, however small the tab.
const MIN_CANVAS_HEIGHT: f32 = 120.0;

/// The slices of an image, open in a tab.
pub(crate) struct SlicesTab {
    /// Where the image is inside the assets folder: `sprites/coins.png`.
    path: String,
    /// The assets folder, where the image and its settings are.
    assets: PathBuf,
    /// The slices, or why the image's settings could not be read.
    slices: Result<Vec<ImageSlice>, String>,
    image: TabImage,
    canvas: ImageCanvas,
    dragging: SliceDragging,
    snapping: Snapping,
    /// “Grid…” or “Automatic…”, while its window is open.
    generator: Option<Generator>,
    /// The slice selected, to edit in the inspector.
    selected: Option<usize>,
    /// Whether the slices changed since they were opened or saved.
    unsaved: bool,
    /// Why the last save failed, until one works, ready to show.
    save_error: Option<String>,
    mode: Mode,
    painting: Painting,
}

/// What the tab edits of the image.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    Slices,
    Paint,
}

impl SlicesTab {
    /// Opens the slices of the image at `path` inside the `assets` folder.
    pub(crate) fn open(assets: &Path, path: String) -> Self {
        let slices = AssetPath::new(&path)
            .and_then(|image| ImageSettings::read(&AssetFolder::new(assets), &image))
            .map(|settings| settings.slices)
            .map_err(|error| error.to_string());
        Self {
            path,
            assets: assets.to_path_buf(),
            slices,
            image: TabImage::NotLoaded,
            canvas: ImageCanvas::default(),
            dragging: SliceDragging::default(),
            snapping: Snapping::to_pixels(DEFAULT_CELL),
            generator: None,
            selected: None,
            unsaved: false,
            save_error: None,
            mode: Mode::Slices,
            painting: Painting::default(),
        }
    }

    /// Switches to the painting mode, as a new image opens.
    pub(crate) const fn start_painting(&mut self) {
        self.mode = Mode::Paint;
    }

    /// Where the image is inside the assets folder.
    pub(crate) fn path(&self) -> &str {
        &self.path
    }

    /// The image's name, `coins.png`, marked if it has unsaved changes.
    pub(crate) fn title(&self) -> String {
        let name = self.path.rsplit('/').next().unwrap_or(&self.path);
        if self.is_unsaved() {
            texts::unsaved_title(name)
        } else {
            name.to_owned()
        }
    }

    /// Whether the slices or the pixels changed since they were opened or
    /// saved.
    pub(crate) fn is_unsaved(&self) -> bool {
        self.unsaved || self.painting.is_unsaved()
    }

    /// Writes what changed: the slices into the image's settings (keeping
    /// the rest of them as the file has it now) and the pixels into the
    /// image. Returns whether both are saved now; if not, the tab shows
    /// why (two slices with one name, for one).
    pub(crate) fn save(&mut self) -> bool {
        let texts = texts::current();
        let slices = self
            .save_slices()
            .map_err(|error| texts.slices_not_saved(&error));
        let pixels = self
            .painting
            .save(&self.assets, &self.path)
            .map_err(|error| texts.image_not_saved(&error));
        self.save_error = slices.err().or(pixels.err());
        self.save_error.is_none()
    }

    /// Writes the slices into the image's settings, if they changed.
    fn save_slices(&mut self) -> Result<(), String> {
        let Ok(slices) = &self.slices else {
            return Ok(());
        };
        if !self.unsaved {
            return Ok(());
        }
        update_image_settings(&self.assets, &self.path, |settings| {
            settings.slices.clone_from(slices);
        })?;
        self.unsaved = false;
        Ok(())
    }

    /// The middle of the tab: the mode, why the last save failed, and the
    /// mode's tools over the image.
    pub(crate) fn show(&mut self, ui: &mut egui::Ui) {
        mode_row(ui, &mut self.mode);
        if let Some(error) = &self.save_error {
            ui.colored_label(ERROR_COLOR, error);
        }
        match self.mode {
            Mode::Slices => self.show_slices(ui),
            Mode::Paint => self.show_painting(ui),
        }
    }

    /// The image, loaded the first time it is needed; `None` if it cannot
    /// be, which the tab says.
    fn texture(&mut self, ui: &mut egui::Ui) -> Option<egui::TextureHandle> {
        if matches!(self.image, TabImage::NotLoaded) {
            self.image = TabImage::load(&self.assets, &self.path, ui.ctx());
        }
        let texture = self.image.texture().cloned();
        if texture.is_none() {
            ui.colored_label(ERROR_COLOR, texts::current().image_not_loaded());
        }
        texture
    }

    /// The painting mode: its tools, and the image painted where the
    /// primary button is held.
    fn show_painting(&mut self, ui: &mut egui::Ui) {
        let texts = texts::current();
        if let Some(reason) = self.painting.prepare(&self.assets, &self.path) {
            ui.colored_label(ERROR_COLOR, texts.cannot_paint(reason));
            return;
        }
        ui.weak(texts.paint_hint());
        ui.separator();
        let Some(mut image) = self.texture(ui) else {
            return;
        };
        self.painting.show_tools(ui);
        let height = canvas_height(ui);
        let frame = self.canvas.show(ui, &image, height);
        if let Some(shown) = self.painting.paint(ui, &frame).and_then(color_image) {
            image.set(shown, egui::TextureOptions::NEAREST);
        }
        pixel_under_pointer_label(ui, &frame);
    }

    /// The slices mode: what is wrong, how to cut, and the image with its
    /// slices.
    fn show_slices(&mut self, ui: &mut egui::Ui) {
        let texts = texts::current();
        if let Err(error) = &self.slices {
            ui.colored_label(ERROR_COLOR, texts.slices_unreadable(error));
            return;
        }
        let Some(image) = self.texture(ui) else {
            return;
        };
        let Ok(slices) = &mut self.slices else {
            return;
        };
        if let Err(error) = validate_slices(slices) {
            ui.colored_label(ERROR_COLOR, error.to_string());
        }
        ui.weak(texts.slices_hint());
        ui.separator();
        if self.generator.is_none() {
            let shown = ImageOfTab {
                assets: &self.assets,
                path: &self.path,
                painted: self.painting.painted(),
            };
            self.generator = generator_buttons(ui, &shown, self.snapping.cell);
        }
        self.snapping.show_row(ui, image_size(&image));
        let height = canvas_height(ui);
        let frame = self.canvas.show(ui, &image, height);
        if let Some(generator) = &mut self.generator {
            paint_slices(ui, &frame, slices, None, None);
            paint_preview(ui, &frame, generator.preview());
            pixel_under_pointer_label(ui, &frame);
            match generator.show(ui.ctx()) {
                Choice::Stay => return,
                Choice::Apply => {
                    *slices = generator.apply(slices);
                    self.selected = None;
                    self.unsaved = true;
                }
                Choice::Cancel => {}
            }
            self.generator = None;
            return;
        }
        if let Some(point) = frame.clicked_point() {
            self.selected = slice_at(slices, point);
        }
        let step = self.snapping.step();
        match self.dragging.follow(&frame, slices, self.selected, step) {
            Dragged::Nothing => {}
            Dragged::Changed => self.unsaved = true,
            Dragged::Cut(region) => {
                slices.push(ImageSlice::new(new_slice_name(slices), region));
                self.selected = Some(slices.len() - 1);
                self.unsaved = true;
            }
        }
        let selected = self.selected.and_then(|index| slices.get(index));
        self.dragging
            .show_cursor(ui, &frame, selected.map(|slice| slice.region));
        self.snapping.paint_cells(&frame, &frame.painter(ui));
        paint_slices(ui, &frame, slices, self.selected, self.dragging.cutting());
        pixel_under_pointer_label(ui, &frame);
        if delete_pressed(ui) {
            self.unsaved |= delete_selected(slices, &mut self.selected);
        }
    }

    /// The inspector of the tab: the slices, and the one selected to edit.
    pub(crate) fn show_inspector(&mut self, ui: &mut egui::Ui) {
        let Ok(slices) = &mut self.slices else {
            return;
        };
        let texts = texts::current();
        ui.strong(texts.slices());
        if slices.is_empty() {
            ui.weak(texts.no_slices_hint());
        }
        for (index, slice) in slices.iter().enumerate() {
            let name = if slice.name.is_empty() {
                texts.unnamed_slice()
            } else {
                &slice.name
            };
            if ui
                .selectable_label(self.selected == Some(index), name)
                .clicked()
            {
                self.selected = Some(index);
            }
        }
        let Some(slice) = self.selected.and_then(|index| slices.get_mut(index)) else {
            return;
        };
        ui.separator();
        let image = self.image.texture().map(image_size);
        self.unsaved |= egui::Grid::new("slice_rows")
            .num_columns(2)
            .spacing(PROPERTY_SPACING)
            .show(ui, |ui| slice_rows(ui, slice, image))
            .inner;
        if ui.button(texts.delete_slice()).clicked() {
            self.unsaved |= delete_selected(slices, &mut self.selected);
        }
    }
}

/// Strokes are undone while the tab paints; its slices keep no steps.
impl Undoable for SlicesTab {
    fn can_undo(&self) -> bool {
        self.mode == Mode::Paint && self.painting.can_undo()
    }

    fn can_redo(&self) -> bool {
        self.mode == Mode::Paint && self.painting.can_redo()
    }

    fn undo(&mut self) {
        if self.mode == Mode::Paint {
            let shown = self.painting.undo().and_then(color_image);
            self.image.show(shown);
        }
    }

    fn redo(&mut self) {
        if self.mode == Mode::Paint {
            let shown = self.painting.redo().and_then(color_image);
            self.image.show(shown);
        }
    }
}

/// The image of the tab, loaded the first time it is shown, when there is
/// a context to load it into.
enum TabImage {
    NotLoaded,
    Loaded(egui::TextureHandle),
    /// It could not be loaded; the reason is logged.
    Failed,
}

impl TabImage {
    fn load(assets: &Path, path: &str, ctx: &egui::Context) -> Self {
        AssetPath::new(path)
            .ok()
            .and_then(|path| load_image_texture(assets, &path, ctx))
            .map_or(Self::Failed, Self::Loaded)
    }

    const fn texture(&self) -> Option<&egui::TextureHandle> {
        match self {
            Self::Loaded(texture) => Some(texture),
            Self::NotLoaded | Self::Failed => None,
        }
    }

    /// Shows `pixels` instead of what the texture had, if there are some
    /// and it is loaded.
    fn show(&mut self, pixels: Option<egui::ColorImage>) {
        if let (Self::Loaded(texture), Some(pixels)) = (self, pixels) {
            texture.set(pixels, egui::TextureOptions::NEAREST);
        }
    }
}

/// “Slices” or “Paint”: what the tab edits of the image.
fn mode_row(ui: &mut egui::Ui, mode: &mut Mode) {
    let texts = texts::current();
    ui.horizontal(|ui| {
        ui.selectable_value(mode, Mode::Slices, texts.slices_mode());
        ui.selectable_value(mode, Mode::Paint, texts.paint_mode());
    });
}

/// The image of a tab: where it is, and its pixels as they are painted if
/// the painting mode read them.
struct ImageOfTab<'tab> {
    assets: &'tab Path,
    path: &'tab str,
    painted: Option<&'tab Image>,
}

impl ImageOfTab<'_> {
    /// Its pixels with the strokes not saved yet, or else as its file
    /// has them; `None` if they cannot be read (the reason is logged).
    fn pixels(&self) -> Option<Image> {
        if let Some(painted) = self.painted {
            return Some(painted.clone());
        }
        AssetPath::new(self.path)
            .and_then(|image| AssetFolder::new(self.assets).load_image(&image))
            .inspect_err(|error| log::warn!("{error}"))
            .ok()
    }
}

/// “Grid…” and “Automatic…”, which open their window for the image
/// `shown`, its grid starting with cells `cell` pixels big.
fn generator_buttons(
    ui: &mut egui::Ui,
    shown: &ImageOfTab<'_>,
    cell: [u32; 2],
) -> Option<Generator> {
    let texts = texts::current();
    let (grid, automatic) = ui
        .horizontal(|ui| {
            let grid = ui
                .button(texts.grid_button())
                .on_hover_text(texts.grid_button_hint())
                .clicked();
            let automatic = ui
                .button(texts.automatic_button())
                .on_hover_text(texts.automatic_button_hint())
                .clicked();
            (grid, automatic)
        })
        .inner;
    if !(grid || automatic) {
        return None;
    }
    let image = shown.pixels()?;
    let prefix = name_stem(shown.path).to_owned();
    Some(if grid {
        Generator::grid(image, prefix, cell)
    } else {
        Generator::automatic(image, prefix)
    })
}

/// The name of the file at `path` without its folders and extension:
/// `coins` for `sprites/coins.png`.
fn name_stem(path: &str) -> &str {
    let name = path.rsplit('/').next().unwrap_or(path);
    name.split('.').next().unwrap_or(name)
}

/// The canvas takes the rest of the tab but the line under it.
fn canvas_height(ui: &egui::Ui) -> f32 {
    let line = ui.text_style_height(&egui::TextStyle::Body) + ui.spacing().item_spacing.y;
    (ui.available_height() - line).max(MIN_CANVAS_HEIGHT)
}

/// Whether Delete was pressed for the tab, not for a text being typed.
fn delete_pressed(ui: &egui::Ui) -> bool {
    !ui.ctx().egui_wants_keyboard_input() && ui.input(|input| input.key_pressed(egui::Key::Delete))
}

/// The name, position and size of `slice`, kept inside an image of
/// `image` pixels when its size is known. Returns whether one changed.
fn slice_rows(ui: &mut egui::Ui, slice: &mut ImageSlice, image: Option<[u32; 2]>) -> bool {
    let texts = texts::current();
    ui.label(texts.slice_name())
        .on_hover_text(texts.slice_name_hint());
    let mut changed = ui.text_edit_singleline(&mut slice.name).changed();
    ui.end_row();
    let region = &mut slice.region;
    changed |= pixel_pair_row(
        ui,
        texts.slice_position(),
        [&mut region.x, &mut region.y],
        0,
    );
    changed |= pixel_pair_row(
        ui,
        texts.slice_size(),
        [&mut region.width, &mut region.height],
        1,
    );
    if changed && let Some(image) = image {
        *region = fit_inside(*region, image);
    }
    changed
}

/// Two whole numbers of pixels side by side, none below `lowest`.
fn pixel_pair_row(ui: &mut egui::Ui, name: &str, values: [&mut u32; 2], lowest: u32) -> bool {
    ui.label(name);
    let changed = ui
        .horizontal(|ui| {
            values.into_iter().fold(false, |changed, value| {
                let drag = egui::DragValue::new(value).range(lowest..=u32::MAX);
                changed | ui.add(drag).changed()
            })
        })
        .inner;
    ui.end_row();
    changed
}

/// `region` moved and cut so it stays on an image of `image` pixels, with
/// at least one pixel.
fn fit_inside(region: PixelRegion, image: [u32; 2]) -> PixelRegion {
    let fit = |at: u32, length: u32, side: u32| {
        let side = side.max(1);
        let at = at.min(side - 1);
        (at, length.clamp(1, side - at))
    };
    let (x, width) = fit(region.x, region.width, image[0]);
    let (y, height) = fit(region.y, region.height, image[1]);
    PixelRegion::new(x, y, width, height)
}

/// Removes the slice selected, if any, and selects none. Returns whether
/// one was removed.
fn delete_selected(slices: &mut Vec<ImageSlice>, selected: &mut Option<usize>) -> bool {
    let Some(index) = selected.take().filter(|index| *index < slices.len()) else {
        return false;
    };
    slices.remove(index);
    true
}

/// The first of `slice1`, `slice2`… that no slice is called.
fn new_slice_name(slices: &[ImageSlice]) -> String {
    // With n slices, one of the first n + 1 names is always free.
    (1..=slices.len() + 1)
        .map(|number| format!("{NEW_SLICE_PREFIX}{number}"))
        .find(|name| slices.iter().all(|slice| slice.name != *name))
        .unwrap_or_else(|| NEW_SLICE_PREFIX.to_owned())
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    #[test]
    fn tabs_start_on_their_slices_and_switch_to_painting() {
        let mut tab = SlicesTab::open(Path::new("assets"), "coins.png".to_owned());
        assert_eq!(tab.mode, Mode::Slices);

        tab.start_painting();

        assert_eq!(tab.mode, Mode::Paint);
    }
    use crate::project::TestDirectory;

    fn slice(name: &str) -> ImageSlice {
        ImageSlice::new(name, PixelRegion::new(0, 0, 4, 4))
    }

    #[test]
    fn generated_names_start_with_the_images_name() {
        assert_eq!(name_stem("sprites/coins.png"), "coins");
        assert_eq!(name_stem("hero.sheet.png"), "hero");
    }

    #[test]
    fn new_slices_get_the_first_free_name() {
        assert_eq!(new_slice_name(&[]), "slice1");
        assert_eq!(
            new_slice_name(&[slice("slice1"), slice("slice3")]),
            "slice2"
        );
    }

    #[test]
    fn regions_are_kept_on_the_image() {
        let image = [32, 16];

        assert_eq!(
            fit_inside(PixelRegion::new(4, 4, 8, 8), image),
            PixelRegion::new(4, 4, 8, 8)
        );
        assert_eq!(
            fit_inside(PixelRegion::new(28, 10, 8, 8), image),
            PixelRegion::new(28, 10, 4, 6)
        );
        assert_eq!(
            fit_inside(PixelRegion::new(40, 40, 8, 8), image),
            PixelRegion::new(31, 15, 1, 1)
        );
    }

    #[test]
    fn deleting_removes_the_slice_selected() {
        let mut slices = vec![slice("a"), slice("b")];
        let mut selected = Some(0);

        assert!(delete_selected(&mut slices, &mut selected));
        assert_eq!(slices, [slice("b")]);
        assert_eq!(selected, None);
        assert!(!delete_selected(&mut slices, &mut selected));
    }

    #[test]
    fn slices_are_read_from_the_settings_beside_the_image() {
        let assets = TestDirectory::new("slices_tab_open");
        fs::create_dir_all(assets.path()).unwrap();
        fs::write(
            assets.path().join("coins.png.image"),
            "format = 1\n\n[[slice]]\nname = \"coin\"\nregion = [0, 0, 8, 8]\n",
        )
        .unwrap();

        let tab = SlicesTab::open(assets.path(), "coins.png".to_owned());

        assert_eq!(
            tab.slices.unwrap(),
            [ImageSlice::new("coin", PixelRegion::new(0, 0, 8, 8))]
        );
    }

    #[test]
    fn saving_keeps_the_other_settings_of_the_image() {
        let assets = TestDirectory::new("slices_tab_save");
        fs::create_dir_all(assets.path()).unwrap();
        let file = assets.path().join("coins.png.image");
        fs::write(&file, "format = 1\nfilter = \"pixelated\"\n").unwrap();
        let mut tab = SlicesTab::open(assets.path(), "coins.png".to_owned());

        tab.slices.as_mut().unwrap().push(slice("coin"));
        tab.unsaved = true;

        assert!(tab.save());
        assert!(!tab.is_unsaved());
        let settings = ImageSettings::from_text(&fs::read_to_string(&file).unwrap()).unwrap();
        assert_eq!(settings.slices, [slice("coin")]);
        assert_eq!(
            settings.filter,
            star_engine::prelude::TextureFilter::Pixelated
        );
    }

    #[test]
    fn slices_with_one_name_are_not_saved() {
        let assets = TestDirectory::new("slices_tab_twins");
        fs::create_dir_all(assets.path()).unwrap();
        let mut tab = SlicesTab::open(assets.path(), "coins.png".to_owned());

        tab.slices = Ok(vec![slice("coin"), slice("coin")]);
        tab.unsaved = true;

        assert!(!tab.save());
        assert!(tab.is_unsaved());
        assert!(tab.save_error.unwrap().contains("coin"));
    }
}
