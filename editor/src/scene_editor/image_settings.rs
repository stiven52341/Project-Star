//! Sprites take the settings of their image (decision 88, part D) when
//! they are made or given it, and when “Apply image settings” is clicked:
//! its filter, its anchor and, if it gives pixels per unit, their size.

use std::path::Path;

use star_engine::prelude::AssetFolder;
use star_engine::star_scene::{ImageSettings, NodeOutline, SpriteOutline};

/// Gives the sprite of `node`, if it has one, the settings of its image.
pub(super) fn give_node_image_settings(node: &mut NodeOutline, assets: &Path) {
    if let Some(sprite) = &mut node.sprite {
        give_image_settings(sprite, assets);
    }
}

/// Gives `sprite` the settings of its image in the `assets` folder. Images
/// of the engine (`@square`) have none; an image or settings that cannot
/// be read leave the sprite as it is, and the reason is logged.
pub(super) fn give_image_settings(sprite: &mut SpriteOutline, assets: &Path) {
    if sprite.texture.builtin_image().is_some() {
        return;
    }
    let folder = AssetFolder::new(assets);
    let read = ImageSettings::read(&folder, &sprite.texture).and_then(|settings| {
        // The image is read only when its size is needed.
        let pixels = match settings.pixels_per_unit {
            Some(_) => {
                let image = folder.load_image(&sprite.texture)?;
                [image.width(), image.height()]
            }
            None => [0, 0],
        };
        Ok((settings, pixels))
    });
    match read {
        Ok((settings, pixels)) => settings.apply_to(sprite, pixels),
        Err(error) => log::warn!("{error}"),
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use star_engine::prelude::{AssetPath, TextureFilter, Vec2};

    use super::super::components::sprite_of;
    use super::*;
    use crate::project::TestDirectory;

    /// An assets folder with `hero.png` (not a real image: only sizes read
    /// it) and, if given, its settings.
    fn assets_with_hero(name: &str, settings: Option<&str>) -> TestDirectory {
        let assets = TestDirectory::new(name);
        fs::create_dir_all(assets.path()).unwrap();
        fs::write(assets.path().join("hero.png"), b"not read").unwrap();
        if let Some(settings) = settings {
            fs::write(assets.path().join("hero.png.image"), settings).unwrap();
        }
        assets
    }

    fn hero() -> SpriteOutline {
        let mut sprite = sprite_of(AssetPath::new("hero.png").unwrap(), Vec2::ONE);
        sprite.size = Vec2::new(3.0, 1.5);
        sprite
    }

    #[test]
    fn sprites_take_the_filter_and_anchor_of_their_image() {
        let settings = "format = 1\nfilter = \"pixelated\"\nanchor = [0.5, 0.0]\n";
        let assets = assets_with_hero("image_settings_given", Some(settings));
        let mut sprite = hero();

        give_image_settings(&mut sprite, assets.path());

        assert_eq!(sprite.filter, TextureFilter::Pixelated);
        assert_eq!(sprite.anchor, Vec2::new(0.5, 0.0));
        assert_eq!(sprite.size, Vec2::new(3.0, 1.5));
    }

    #[test]
    fn images_without_settings_leave_the_sprite_as_it_was() {
        let assets = assets_with_hero("image_settings_none", None);
        let mut sprite = hero();

        give_image_settings(&mut sprite, assets.path());

        assert_eq!(sprite, hero());
    }

    #[test]
    fn settings_or_images_that_cannot_be_read_leave_the_sprite_as_it_was() {
        let broken = assets_with_hero("image_settings_broken", Some("format = 1\nfilter = 3"));
        let mut sprite = hero();
        sprite.filter = TextureFilter::Pixelated;
        give_image_settings(&mut sprite, broken.path());
        assert_eq!(sprite.filter, TextureFilter::Pixelated);

        // Sizes read the image, which is not a real one here.
        let sized = "format = 1\nfilter = \"pixelated\"\npixels_per_unit = 32.0\n";
        let unreadable = assets_with_hero("image_settings_unreadable", Some(sized));
        let mut sprite = hero();
        give_image_settings(&mut sprite, unreadable.path());
        assert_eq!(sprite, hero());
    }

    #[test]
    fn images_of_the_engine_have_no_settings() {
        let assets = TestDirectory::new("image_settings_builtin");
        let mut square = sprite_of(AssetPath::new("@square").unwrap(), Vec2::ONE);
        square.filter = TextureFilter::Pixelated;

        give_image_settings(&mut square, assets.path());

        assert_eq!(square.filter, TextureFilter::Pixelated);
    }
}
