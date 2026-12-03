//! The settings file beside an image (`hero.png.image`), shared by the
//! image's inspector (filter, pixels per unit, anchor) and its slices tab.
//! Each writes only its own part over what the file has now, so one never
//! puts back what the other changed since it was opened.

use std::fs;
use std::path::Path;

use star_engine::prelude::{AssetFolder, AssetPath};
use star_engine::star_scene::ImageSettings;

/// Reads the settings of the image at `image` of the `assets` folder (the
/// defaults if it has none), lets `change` change them, and writes them
/// back.
///
/// # Errors
///
/// Says why, if `image` is not a valid asset path, its settings cannot be
/// read or are not valid, or the file cannot be written.
pub(crate) fn update_image_settings(
    assets: &Path,
    image: &str,
    change: impl FnOnce(&mut ImageSettings),
) -> Result<(), String> {
    let image = AssetPath::new(image).map_err(|error| error.to_string())?;
    let folder = AssetFolder::new(assets);
    let mut settings = ImageSettings::read(&folder, &image).map_err(|error| error.to_string())?;
    change(&mut settings);
    let text = settings.to_text().map_err(|error| error.to_string())?;
    let path = ImageSettings::path_of(&image).map_err(|error| error.to_string())?;
    // A folder made from a directory always has files on disk.
    let file = folder
        .file_of(&path)
        .ok_or_else(|| format!("\"{path}\" has no file on disk"))?;
    fs::write(file, text).map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::TestDirectory;
    use star_engine::prelude::TextureFilter;
    use star_engine::star_render::PixelRegion;
    use star_engine::star_scene::ImageSlice;

    #[test]
    fn changes_keep_what_the_file_has_now() {
        let assets = TestDirectory::new("image_settings_file_keep");
        fs::create_dir_all(assets.path()).unwrap();
        fs::write(
            assets.path().join("coins.png.image"),
            "format = 1\n\n[[slice]]\nname = \"coin\"\nregion = [0, 0, 8, 8]\n",
        )
        .unwrap();

        update_image_settings(assets.path(), "coins.png", |settings| {
            settings.filter = TextureFilter::Pixelated;
        })
        .unwrap();

        let text = fs::read_to_string(assets.path().join("coins.png.image")).unwrap();
        let settings = ImageSettings::from_text(&text).unwrap();
        assert_eq!(settings.filter, TextureFilter::Pixelated);
        assert_eq!(
            settings.slices,
            [ImageSlice::new("coin", PixelRegion::new(0, 0, 8, 8))]
        );
    }

    #[test]
    fn images_without_settings_get_a_file() {
        let assets = TestDirectory::new("image_settings_file_new");
        fs::create_dir_all(assets.path()).unwrap();

        update_image_settings(assets.path(), "gem.png", |settings| {
            settings.slices = vec![ImageSlice::new("gem", PixelRegion::new(0, 0, 4, 4))];
        })
        .unwrap();

        let text = fs::read_to_string(assets.path().join("gem.png.image")).unwrap();
        assert_eq!(ImageSettings::from_text(&text).unwrap().slices.len(), 1);
    }

    #[test]
    fn invalid_changes_are_not_written() {
        let assets = TestDirectory::new("image_settings_file_invalid");
        fs::create_dir_all(assets.path()).unwrap();

        let saved = update_image_settings(assets.path(), "gem.png", |settings| {
            settings.slices = vec![ImageSlice::new("", PixelRegion::new(0, 0, 4, 4))];
        });

        assert!(saved.unwrap_err().contains("no name"));
        assert!(!assets.path().join("gem.png.image").exists());
    }
}
