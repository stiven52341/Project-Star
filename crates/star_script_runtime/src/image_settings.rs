//! A `Sprite` made while a game runs starts as the settings of its image
//! say (decision 88, part D): pixelated or smooth, sized by the image's
//! pixels per unit, and anchored where they put it. The settings are read
//! through the engine, which sets the loader when the game starts
//! ([`set_loader`]); each image's once. Programs without a game (console
//! programs) have no loader: their sprites start as they always did. The
//! game runs on one thread, so all of it is per thread.

use std::cell::RefCell;
use std::collections::HashMap;
use std::io::Write as _;

/// How a sprite of an image starts, with the words and values of
/// StarScript's `Sprite`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ImageStart {
    /// `pixelated`
    pub pixelated: bool,
    /// `width` and `height`, if the settings give pixels per unit; else the
    /// sprite keeps its own.
    pub size: Option<[f32; 2]>,
    /// `anchor_x` and `anchor_y`.
    pub anchor: [f32; 2],
}

/// Reads how sprites of the image at an asset path start, or explains why
/// it cannot.
type Loader = Box<dyn Fn(&str) -> Result<ImageStart, String>>;

thread_local! {
    static LOADER: RefCell<Option<Loader>> = const { RefCell::new(None) };
    static LOADED: RefCell<HashMap<String, Option<ImageStart>>> = RefCell::new(HashMap::new());
}

/// Sets how the settings of images are read. Called once, before the
/// game is created.
pub fn set_loader(loader: impl Fn(&str) -> Result<ImageStart, String> + 'static) {
    LOADER.with(|current| {
        if let Ok(mut current) = current.try_borrow_mut() {
            *current = Some(Box::new(loader));
        }
    });
    LOADED.with(|loaded| {
        if let Ok(mut loaded) = loaded.try_borrow_mut() {
            loaded.clear();
        }
    });
}

/// How a sprite of the image at `texture` starts: `None` without a game,
/// or if its settings cannot be read (the reason is written once).
pub(crate) fn start_of(texture: &str) -> Option<ImageStart> {
    if let Some(loaded) = LOADED.with(|loaded| loaded.borrow().get(texture).copied()) {
        return loaded;
    }
    let result = LOADER.with(|loader| loader.borrow().as_ref().map(|loader| loader(texture)))?;
    let loaded = result
        .inspect_err(|reason| {
            // Nothing can be reported if the error output itself fails.
            let _ = writeln!(
                std::io::stderr(),
                "warning: the settings of the image \"{texture}\" are not used: {reason}"
            );
        })
        .ok();
    LOADED.with(|cache| {
        cache.borrow_mut().insert(texture.to_owned(), loaded);
    });
    loaded
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::rc::Rc;

    use super::*;
    use crate::node_classes::SpriteFields;
    use crate::test_host::TestHost;

    const PIXEL_ART: ImageStart = ImageStart {
        pixelated: true,
        size: Some([2.0, 1.0]),
        anchor: [0.5, 0.0],
    };

    #[test]
    fn sprites_start_as_the_settings_of_their_image() {
        set_loader(|path| match path {
            "hero.png" => Ok(PIXEL_ART),
            _ => Ok(ImageStart {
                pixelated: false,
                size: None,
                anchor: [0.5, 0.5],
            }),
        });

        let hero = SpriteFields::<TestHost>::new("hero.png".to_owned());
        let rock = SpriteFields::<TestHost>::new("rock.png".to_owned());

        assert!(hero.pixelated.get());
        assert_eq!((hero.width.get(), hero.height.get()), (2.0, 1.0));
        assert_eq!((hero.anchor_x.get(), hero.anchor_y.get()), (0.5, 0.0));
        assert_eq!((rock.width.get(), rock.height.get()), (1.0, 1.0));
        assert!(!rock.pixelated.get());
    }

    #[test]
    fn each_image_is_read_once() {
        let reads = Rc::new(Cell::new(0));
        let counted = Rc::clone(&reads);
        set_loader(move |_| {
            counted.set(counted.get() + 1);
            Err("no such file".to_owned())
        });

        let first = SpriteFields::<TestHost>::new("lost.png".to_owned());
        let second = SpriteFields::<TestHost>::new("lost.png".to_owned());

        assert_eq!(reads.get(), 1);
        assert!(!first.pixelated.get() && !second.pixelated.get());
        assert_eq!((second.width.get(), second.anchor_x.get()), (1.0, 0.5));
    }

    #[test]
    fn sprites_without_a_game_start_as_always() {
        // Test threads start without a loader, as console programs do.
        let sprite = SpriteFields::<TestHost>::new("hero.png".to_owned());

        assert!(!sprite.pixelated.get());
        assert_eq!((sprite.width.get(), sprite.height.get()), (1.0, 1.0));
    }
}
