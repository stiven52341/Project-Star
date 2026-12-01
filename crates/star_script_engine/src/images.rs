//! The settings of the images of the game's asset folder, read for the
//! sprites made while it runs (decision 88, part D).

use star_engine::star_assets::{AssetFolder, AssetPath};
use star_engine::star_render::TextureFilter;
use star_engine::star_scene::ImageSettings;
use star_script_runtime::image_settings::ImageStart;

/// How sprites of the image at `path` of the asset `folder` start: as the
/// settings beside it say, or as the engine's defaults if it has none. The
/// image itself is read only if its size is needed.
///
/// # Errors
///
/// Why the settings or the image could not be read, for the warning the
/// game writes.
pub fn read_image_start(folder: &AssetFolder, path: &str) -> Result<ImageStart, String> {
    let image = AssetPath::new(path).map_err(|error| error.to_string())?;
    let settings = ImageSettings::read(folder, &image).map_err(|error| error.to_string())?;
    let size = match settings.pixels_per_unit {
        Some(_) => {
            let pixels = folder
                .load_image(&image)
                .map_err(|error| error.to_string())?;
            settings
                .size_of([pixels.width(), pixels.height()])
                .map(|size| [size.x, size.y])
        }
        None => None,
    };
    Ok(ImageStart {
        pixelated: settings.filter == TextureFilter::Pixelated,
        size,
        anchor: [settings.anchor.x, settings.anchor.y],
    })
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    const CRATE: &[u8] = include_bytes!("../../star_script/tests/games/crate.png");
    const CRATE_SETTINGS: &str = include_str!("../../star_script/tests/games/crate.png.image");

    /// An asset folder of its own with `crate.png` (32 x 16 pixels) and,
    /// if given, its settings.
    fn folder(name: &str, settings: Option<&str>) -> AssetFolder {
        let root = std::env::temp_dir().join(format!("star_script_engine_images_{name}"));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).expect("folder created");
        fs::write(root.join("crate.png"), CRATE).expect("image written");
        if let Some(settings) = settings {
            fs::write(root.join("crate.png.image"), settings).expect("settings written");
        }
        AssetFolder::new(root)
    }

    #[test]
    fn images_start_sprites_as_their_settings_say() {
        let start = read_image_start(&folder("given", Some(CRATE_SETTINGS)), "crate.png");

        assert_eq!(
            start,
            Ok(ImageStart {
                pixelated: true,
                size: Some([2.0, 1.0]),
                anchor: [0.5, 0.0],
            })
        );
    }

    #[test]
    fn images_without_settings_start_sprites_as_always() {
        let start = read_image_start(&folder("none", None), "crate.png");

        assert_eq!(
            start,
            Ok(ImageStart {
                pixelated: false,
                size: None,
                anchor: [0.5, 0.5],
            })
        );
    }

    #[test]
    fn settings_that_cannot_be_used_are_explained() {
        let broken = folder("broken", Some("format = 1\nfilter = 3"));
        assert!(read_image_start(&broken, "crate.png").is_err());

        let sized = "format = 1\npixels_per_unit = 8.0\n";
        let missing = folder("missing", Some(sized));
        fs::write(
            missing.root().expect("on disk").join("lost.png.image"),
            sized,
        )
        .expect("settings written");
        let error = read_image_start(&missing, "lost.png").expect_err("no image");
        assert!(error.contains("lost.png"), "{error}");
    }
}
