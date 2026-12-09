//! The settings of an image of the assets folder in the inspector
//! (decision 88, part D), shown when the image is clicked in the assets
//! panel: its filter, pixels per unit and anchor, which new sprites of it
//! take, and how its textures on 3D meshes are made (decision 96). Every
//! change is saved at once in the file beside the image, over what the
//! file has then, so the slices cut in its tab stay.

use std::path::{Path, PathBuf};

use eframe::egui;
use star_engine::prelude::{AssetFolder, AssetPath, TextureFilter};
use star_engine::star_scene::ImageSettings;

use super::texture_import_rows::texture_import_rows;
use crate::image_settings_file::update_image_settings;
use crate::style::{ERROR_COLOR, PROPERTY_SPACING};
use crate::texts;
use crate::texture_cache::CompressionStatus;

/// The pixels per unit a sprite starts with when “Size from pixels” is
/// turned on: a common size of pixel-art tiles.
const DEFAULT_PIXELS_PER_UNIT: f32 = 16.0;
/// The fewest and the most pixels per unit the inspector sets.
const PIXELS_PER_UNIT_RANGE: std::ops::RangeInclusive<f32> = 0.01..=10_000.0;
/// How much dragging the pixels per unit changes them.
const PIXELS_PER_UNIT_STEP: f64 = 0.5;
/// How much dragging an anchor's coordinate changes it.
const ANCHOR_STEP: f64 = 0.01;

/// An image whose settings the inspector shows.
pub(super) struct ImageInspector {
    /// Where the image is inside the assets folder.
    path: String,
    /// The assets folder, where the image and its settings are.
    assets: PathBuf,
    /// Its settings, or why they could not be read.
    settings: Result<ImageSettings, String>,
    /// The image's width and height, if it could be read.
    pixels: Option<[u32; 2]>,
    /// Why the last save failed, until one works.
    save_error: Option<String>,
}

impl ImageInspector {
    /// The settings of the image at `path` of the `assets` folder; `None`
    /// if it is not a valid asset path.
    pub(super) fn open(assets: &Path, path: String) -> Option<Self> {
        let image = AssetPath::new(&path).ok()?;
        let folder = AssetFolder::new(assets);
        let settings = ImageSettings::read(&folder, &image).map_err(|error| error.to_string());
        let pixels = folder
            .load_image(&image)
            .ok()
            .map(|image| [image.width(), image.height()]);
        Some(Self {
            path,
            assets: assets.to_path_buf(),
            settings,
            pixels,
            save_error: None,
        })
    }

    /// Whether it shows the image at `path`, or one inside the folder at
    /// `path`.
    pub(super) fn is_of(&self, path: &str) -> bool {
        self.path == path
            || self
                .path
                .strip_prefix(path)
                .is_some_and(|rest| rest.starts_with('/'))
    }

    /// Where the image is inside the assets folder.
    pub(super) fn path(&self) -> &str {
        &self.path
    }

    /// The settings to edit, saved as soon as they change, and “Edit
    /// slices…”, with how its compressed textures are going
    /// (`compression`). Returns whether “Edit slices…” was clicked.
    pub(super) fn show(
        &mut self,
        ui: &mut egui::Ui,
        compression: Option<&CompressionStatus>,
    ) -> bool {
        let texts = texts::current();
        ui.strong(&self.path);
        ui.weak(texts.image_settings_hint());
        let edit_slices = ui
            .button(texts.edit_slices())
            .on_hover_text(texts.edit_slices_hint())
            .clicked();
        ui.separator();
        let settings = match &mut self.settings {
            Ok(settings) => settings,
            Err(error) => {
                ui.colored_label(ERROR_COLOR, error.as_str());
                return edit_slices;
            }
        };
        let mut changed = egui::Grid::new("image_settings")
            .num_columns(2)
            .spacing(PROPERTY_SPACING)
            .show(ui, |ui| edit_settings(ui, settings))
            .inner;
        if let Some(size) = self.pixels.and_then(|pixels| settings.size_of(pixels)) {
            ui.weak(texts.whole_image_units(size.x, size.y));
        }
        ui.separator();
        ui.strong(texts.on_3d_meshes());
        ui.weak(texts.on_3d_meshes_hint());
        changed |= egui::Grid::new("texture_import")
            .num_columns(2)
            .spacing(PROPERTY_SPACING)
            .show(ui, |ui| texture_import_rows(ui, &mut settings.texture))
            .inner;
        if settings.texture.compression.is_some() {
            show_compression_status(ui, compression);
        }
        if changed {
            self.save_error = save_settings(&self.assets, &self.path, settings).err();
        }
        if let Some(error) = &self.save_error {
            ui.colored_label(ERROR_COLOR, texts.image_settings_unsaved(error));
        }
        edit_slices
    }
}

/// How the image's compressed textures are going; nothing until the
/// editor looks at them.
fn show_compression_status(ui: &mut egui::Ui, status: Option<&CompressionStatus>) {
    let texts = texts::current();
    match status {
        None => {}
        Some(CompressionStatus::Compressing) => {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.weak(texts.compressing());
            });
        }
        Some(CompressionStatus::Done) => {
            ui.weak(texts.compressed());
        }
        Some(&CompressionStatus::UnevenSides { width, height }) => {
            ui.colored_label(ERROR_COLOR, texts.uneven_sides(width, height));
        }
        Some(CompressionStatus::Failed(error)) => {
            ui.colored_label(ERROR_COLOR, texts.compression_failed(error));
        }
    }
}

/// Writes the settings the inspector edits over those of the file beside
/// the image at `path` of `assets`, keeping its slices as the file has
/// them.
fn save_settings(assets: &Path, path: &str, settings: &ImageSettings) -> Result<(), String> {
    let (filter, pixels_per_unit, anchor, texture) = (
        settings.filter,
        settings.pixels_per_unit,
        settings.anchor,
        settings.texture,
    );
    update_image_settings(assets, path, |on_disk| {
        on_disk.filter = filter;
        on_disk.pixels_per_unit = pixels_per_unit;
        on_disk.anchor = anchor;
        on_disk.texture = texture;
    })
}

/// The rows of the settings. Returns whether one changed.
fn edit_settings(ui: &mut egui::Ui, settings: &mut ImageSettings) -> bool {
    let texts = texts::current();
    ui.label(texts.filter);
    let before = settings.filter;
    egui::ComboBox::from_id_salt("image_settings_filter")
        .selected_text(texts.filter_name(settings.filter))
        .show_ui(ui, |ui| {
            for filter in [TextureFilter::Smooth, TextureFilter::Pixelated] {
                ui.selectable_value(&mut settings.filter, filter, texts.filter_name(filter));
            }
        });
    ui.end_row();
    let mut changed = settings.filter != before;
    changed |= pixels_per_unit_rows(ui, &mut settings.pixels_per_unit);
    ui.label(texts.anchor);
    changed |= ui
        .horizontal(|ui| {
            let anchor = &mut settings.anchor;
            [&mut anchor.x, &mut anchor.y]
                .into_iter()
                .fold(false, |changed, value| {
                    let drag = egui::DragValue::new(value)
                        .range(0.0..=1.0)
                        .speed(ANCHOR_STEP);
                    changed | ui.add(drag).changed()
                })
        })
        .inner;
    ui.end_row();
    changed
}

/// “Size from pixels”, and the pixels per unit while it is on.
fn pixels_per_unit_rows(ui: &mut egui::Ui, pixels_per_unit: &mut Option<f32>) -> bool {
    let texts = texts::current();
    let mut sized = pixels_per_unit.is_some();
    ui.label(texts.size_from_pixels())
        .on_hover_text(texts.size_from_pixels_hint());
    let mut changed = ui.checkbox(&mut sized, "").changed();
    ui.end_row();
    if changed {
        *pixels_per_unit = sized.then_some(DEFAULT_PIXELS_PER_UNIT);
    }
    if let Some(pixels) = pixels_per_unit {
        ui.label(texts.pixels_per_unit());
        let drag = egui::DragValue::new(pixels)
            .range(PIXELS_PER_UNIT_RANGE)
            .speed(PIXELS_PER_UNIT_STEP);
        changed |= ui.add(drag).changed();
        ui.end_row();
    }
    changed
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;
    use crate::project::TestDirectory;

    #[test]
    fn images_are_inspected_with_the_settings_beside_them() {
        let assets = TestDirectory::new("image_inspector_open");
        fs::create_dir_all(assets.path()).unwrap();
        fs::write(
            assets.path().join("hero.png.image"),
            "format = 1\nfilter = \"pixelated\"\n",
        )
        .unwrap();

        let inspector = ImageInspector::open(assets.path(), "hero.png".to_owned()).unwrap();

        let settings = inspector.settings.unwrap();
        assert_eq!(settings.filter, TextureFilter::Pixelated);
        assert_eq!(inspector.pixels, None);
    }

    #[test]
    fn saving_keeps_the_slices_and_writes_how_meshes_take_the_image() {
        let assets = TestDirectory::new("image_inspector_save");
        fs::create_dir_all(assets.path()).unwrap();
        let file = assets.path().join("floor.png.image");
        fs::write(
            &file,
            "format = 1\n\n[[slice]]\nname = \"tile\"\nregion = [0, 0, 8, 8]\n",
        )
        .unwrap();
        let mut settings = ImageSettings::default();
        settings.texture.wrap = star_engine::star_render::TextureWrap::Mirror;
        settings.texture.max_size = Some(256);

        save_settings(assets.path(), "floor.png", &settings).unwrap();

        let saved = ImageSettings::from_text(&fs::read_to_string(&file).unwrap()).unwrap();
        assert_eq!(saved.texture, settings.texture);
        assert_eq!(saved.slices.len(), 1, "the slices stay");
    }

    #[test]
    fn broken_settings_are_explained() {
        let assets = TestDirectory::new("image_inspector_broken");
        fs::create_dir_all(assets.path()).unwrap();
        fs::write(assets.path().join("hero.png.image"), "format = 7").unwrap();

        let inspector = ImageInspector::open(assets.path(), "hero.png".to_owned()).unwrap();

        assert!(inspector.settings.unwrap_err().contains("format"));
    }

    #[test]
    fn inspectors_know_the_image_and_its_folders() {
        let assets = TestDirectory::new("image_inspector_of");
        let inspector = ImageInspector::open(assets.path(), "sprites/hero.png".to_owned()).unwrap();

        assert!(inspector.is_of("sprites/hero.png"));
        assert!(inspector.is_of("sprites"));
        assert!(!inspector.is_of("sprite"));
        assert!(!inspector.is_of("sprites/hero.png.bak"));
    }
}
