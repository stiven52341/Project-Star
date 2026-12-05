//! Sprites that play the clips of `.frames` files (decision 78).
//!
//! A `Sprite` names a `.frames` file in its `frames` field. Every frame,
//! after the sprite's `update`, [`advance`] gives it the file's image and
//! cells, and the cell or the slice its clip is on (decision 88, part B4:
//! a slice of another size gives the sprite another size too). The files are read through the
//! engine, which sets the loader when the game starts ([`set_loader`]);
//! each file is read once. The game runs on one thread, so all of it is per
//! thread.

use std::cell::RefCell;
use std::collections::HashMap;
use std::io::Write as _;
use std::rc::Rc;

use crate::node_classes::SpriteFields;
use crate::nodes::Host;

/// The animations of a sprite sheet, with the words and values of
/// StarScript's `Sprite`.
#[derive(Debug, Clone, PartialEq)]
pub struct SheetClips {
    /// Asset path of the image.
    pub texture: String,
    /// How many cells wide the image is.
    pub columns: i32,
    /// How many cells tall the image is.
    pub rows: i32,
    /// The pixels per unit of the image's settings, if they give them:
    /// a slice shown is then as big as its pixels divided by them.
    pub pixels_per_unit: Option<f32>,
    /// The width and height in pixels of each slice of the image, by name.
    pub slice_sizes: HashMap<String, [f32; 2]>,
    /// The animations, each with a different name.
    pub clips: Vec<SheetClip>,
}

/// One animation of a [`SheetClips`].
#[derive(Debug, Clone, PartialEq)]
pub struct SheetClip {
    /// What scripts play it by.
    pub name: String,
    /// The cells or slices shown, in order; never empty.
    pub frames: SheetFrames,
    /// Frames shown per second; above zero.
    pub speed: f32,
    /// Whether it starts over after its last frame, or stays on it.
    pub looping: bool,
}

/// The parts of the image a [`SheetClip`] shows.
#[derive(Debug, Clone, PartialEq)]
pub enum SheetFrames {
    /// Cells of the sheet, counted from the top-left one, row by row.
    Cells(Vec<i32>),
    /// Names of slices of the image.
    Slices(Vec<String>),
}

impl SheetFrames {
    fn len(&self) -> usize {
        match self {
            Self::Cells(cells) => cells.len(),
            Self::Slices(slices) => slices.len(),
        }
    }
}

impl SheetClips {
    fn clip(&self, name: &str) -> Option<&SheetClip> {
        self.clips.iter().find(|clip| clip.name == name)
    }

    /// The slices clips show that the image does not have.
    fn unknown_slices(&self) -> impl Iterator<Item = &str> {
        self.clips
            .iter()
            .filter_map(|clip| match &clip.frames {
                SheetFrames::Slices(slices) => Some(slices),
                SheetFrames::Cells(_) => None,
            })
            .flatten()
            .filter(|slice| !self.slice_sizes.contains_key(slice.as_str()))
            .map(String::as_str)
    }
}

/// Reads the `.frames` file at an asset path, or explains why it cannot.
type Loader = Box<dyn Fn(&str) -> Result<SheetClips, String>>;

/// A read file, or `None` if it could not be read.
type Loaded = Option<Rc<SheetClips>>;

thread_local! {
    static LOADER: RefCell<Option<Loader>> = const { RefCell::new(None) };
    static LOADED: RefCell<HashMap<String, Loaded>> = RefCell::new(HashMap::new());
}

/// Sets how `.frames` files are read. Called once, before the game is
/// created.
pub fn set_loader(loader: impl Fn(&str) -> Result<SheetClips, String> + 'static) {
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

/// `func play`: plays the clip `name` of the sprite's `frames` from its
/// first frame, unless it is already playing it.
pub fn play<H: Host>(node: &H::Node, name: &str) {
    H::with_sprite(node, |sprite| {
        let same = sprite.playing.get() && sprite.animation.read(|current| current == name);
        if !same {
            sprite.animation.set(name.to_owned());
            sprite.clip_time.set(0.0);
            sprite.playing.set(true);
        }
    });
}

/// `func stop`: stops the sprite's clip on the frame it shows.
pub fn stop<H: Host>(node: &H::Node) {
    H::with_sprite(node, |sprite| sprite.playing.set(false));
}

/// `func is_playing`: whether the sprite's clip is playing; a clip that
/// does not loop stops on its last frame.
#[must_use]
pub fn is_playing<H: Host>(node: &H::Node) -> bool {
    H::with_sprite(node, |sprite| sprite.playing.get()).unwrap_or(false)
}

/// `func animation`: the clip the sprite plays, or played last; empty
/// before any.
#[must_use]
pub fn animation<H: Host>(node: &H::Node) -> String {
    H::with_sprite(node, |sprite| sprite.animation.get()).unwrap_or_default()
}

/// Moves the clip of `node`, if it is a sprite with `frames`, `delta`
/// seconds on: it shows the file's image and cells, and the cell or slice
/// its clip is on. Called after the node's `update`, so a clip played there shows
/// its first frame in the same frame. When a clip that does not loop ends,
/// the node's `animation_finished` runs with its name.
pub fn advance<H: Host>(node: &H::Node, delta: f32) {
    let finished = H::with_sprite(node, |sprite| advance_sprite(sprite, delta)).flatten();
    if let Some(name) = finished {
        H::animation_finished(node, &name);
    }
}

/// [`advance`] on the fields of a sprite; the name of the clip that ended,
/// if one did.
fn advance_sprite<H: Host>(sprite: &SpriteFields<H>, delta: f32) -> Option<String> {
    let sheet = sprite
        .frames
        .read(|path| if path.is_empty() { None } else { load(path) })?;
    show_image(sprite, &sheet);
    let finished = play_clip(sprite, &sheet, delta);
    show_cells(sprite, &sheet);
    finished
}

/// Moves the clip `sprite` plays `delta` seconds on, showing the frame it
/// is on; the name of the clip that ended, if one did.
fn play_clip<H: Host>(sprite: &SpriteFields<H>, sheet: &SheetClips, delta: f32) -> Option<String> {
    if !sprite.playing.get() {
        return None;
    }
    let found = sprite.animation.read(|name| {
        let clip = sheet.clip(name);
        if clip.is_none() {
            sprite.frames.read(|path| warn_missing_clip(path, name));
        }
        clip
    });
    let Some(clip) = found else {
        sprite.playing.set(false);
        return None;
    };
    let (index, time) = clip_position(clip, sprite.clip_time.get());
    let last = clip.frames.len().saturating_sub(1);
    show_frame(sprite, sheet, &clip.frames, index.min(last));
    sprite.clip_time.set(time + delta);
    let ended = !clip.looping && index >= clip.frames.len();
    ended.then(|| {
        sprite.playing.set(false);
        clip.name.clone()
    })
}

/// The frame of `clip` shown after `time` seconds (past its end for a
/// clip that does not loop and has ended), and the time kept for it: a
/// looping clip's time goes round its length, so it never grows without
/// end.
fn clip_position(clip: &SheetClip, time: f32) -> (usize, f32) {
    #[expect(
        clippy::cast_precision_loss,
        reason = "a clip has far fewer frames than f32 counts exactly"
    )]
    let length = clip.frames.len() as f32 / clip.speed;
    let time = if clip.looping {
        time.rem_euclid(length)
    } else {
        time
    };
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "the time and the speed are never negative, and the frame is rounded down on purpose"
    )]
    let shown = (time * clip.speed).floor() as usize;
    let index = if clip.looping {
        shown % clip.frames.len()
    } else {
        shown
    };
    (index, time)
}

/// Shows the frame at `index` of `frames`: a cell leaves the slice the
/// sprite showed, a slice is shown whole.
fn show_frame<H: Host>(
    sprite: &SpriteFields<H>,
    sheet: &SheetClips,
    frames: &SheetFrames,
    index: usize,
) {
    match frames {
        SheetFrames::Cells(cells) => {
            if let Some(&cell) = cells.get(index) {
                if sprite.slice.read(|slice| !slice.is_empty()) {
                    sprite.slice.set(String::new());
                }
                sprite.frame.set(cell);
            }
        }
        SheetFrames::Slices(slices) => {
            if let Some(slice) = slices.get(index) {
                show_slice(sprite, sheet, slice);
            }
        }
    }
}

/// Shows the slice `name`, sized as [`slice_size`] says. Only a change of
/// slice touches the sprite, so a script may resize it between changes
/// and nothing is copied while it stays the same.
fn show_slice<H: Host>(sprite: &SpriteFields<H>, sheet: &SheetClips, name: &str) {
    if sprite.slice.read(|current| current == name) {
        return;
    }
    let shown = [sprite.width.get(), sprite.height.get()];
    let previous = sprite
        .slice
        .read(|current| sheet.slice_sizes.get(current).copied());
    if let Some([width, height]) = slice_size(sheet, shown, previous, name) {
        sprite.width.set(width);
        sprite.height.set(height);
    }
    sprite.slice.set(name.to_owned());
    sprite.frame.set(0);
}

/// How big the slice `name` is shown, as the owner chose (2026-12-05): its
/// pixels divided by the image's pixels per unit; without them, the size
/// `shown` of the `previous` slice (its pixels) scaled to this one's, so
/// the first slice keeps the sprite's size and the others keep its scale.
/// `None` keeps the size: the slice or the previous one is not known.
fn slice_size(
    sheet: &SheetClips,
    shown: [f32; 2],
    previous: Option<[f32; 2]>,
    name: &str,
) -> Option<[f32; 2]> {
    let [width, height] = *sheet.slice_sizes.get(name)?;
    if let Some(per_unit) = sheet.pixels_per_unit {
        return Some([width / per_unit, height / per_unit]);
    }
    let [before_width, before_height] = previous?;
    (before_width > 0.0 && before_height > 0.0).then(|| {
        [
            shown[0] * width / before_width,
            shown[1] * height / before_height,
        ]
    })
}

/// Gives `sprite` the image of `sheet`, changing only what differs, so
/// nothing is copied while it stays the same.
fn show_image<H: Host>(sprite: &SpriteFields<H>, sheet: &SheetClips) {
    if sprite.texture.read(|texture| *texture != sheet.texture) {
        sprite.texture.set(sheet.texture.clone());
    }
}

/// Gives `sprite` the cells of `sheet`, or one cell while it shows a
/// slice: a slice is a frame whole, not cut again.
fn show_cells<H: Host>(sprite: &SpriteFields<H>, sheet: &SheetClips) {
    let (columns, rows) = if sprite.slice.read(String::is_empty) {
        (sheet.columns, sheet.rows)
    } else {
        (1, 1)
    };
    sprite.columns.set(columns);
    sprite.rows.set(rows);
}

/// The `.frames` file at `path`, read the first time it is needed. `None`
/// if it cannot be read: the reason is written once.
fn load(path: &str) -> Loaded {
    if let Some(loaded) = LOADED.with(|loaded| loaded.borrow().get(path).cloned()) {
        return loaded;
    }
    let result = LOADER.with(|loader| match &*loader.borrow() {
        Some(loader) => loader(path),
        None => Err("animations can only be loaded while a game runs".to_owned()),
    });
    let loaded = match result {
        Ok(sheet) => {
            warn_unknown_slices(path, &sheet);
            Some(Rc::new(sheet))
        }
        Err(reason) => {
            warn(&format!("cannot load the frames \"{path}\": {reason}"));
            None
        }
    };
    LOADED.with(|cache| {
        cache.borrow_mut().insert(path.to_owned(), loaded.clone());
    });
    loaded
}

/// Writes once, when the file is read, each slice its clips show that its
/// image does not have: the sprite shows its region on those frames.
fn warn_unknown_slices(path: &str, sheet: &SheetClips) {
    for slice in sheet.unknown_slices() {
        warn(&format!(
            "the frames \"{path}\" show the slice \"{slice}\", which the image \"{}\" does not have",
            sheet.texture
        ));
    }
}

fn warn_missing_clip(path: &str, name: &str) {
    warn(&format!("the frames \"{path}\" have no clip \"{name}\""));
}

fn warn(message: &str) {
    // Nothing can be reported if the error output itself fails.
    let _ = writeln!(std::io::stderr(), "warning: {message}");
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::*;
    use crate::test_host::{TestHost, TestNode};

    const FRAME_TIME: f32 = 0.1;

    fn hero_sheet() -> SheetClips {
        let clip = |name: &str, frames: &[i32], looping| SheetClip {
            name: name.to_owned(),
            frames: SheetFrames::Cells(frames.to_vec()),
            speed: 1.0 / FRAME_TIME,
            looping,
        };
        SheetClips {
            texture: "sprites/hero.png".to_owned(),
            columns: 4,
            rows: 2,
            pixels_per_unit: None,
            slice_sizes: HashMap::new(),
            clips: vec![
                clip("run", &[4, 5, 6], true),
                clip("attack", &[1, 2], false),
            ],
        }
    }

    /// A sheet with a clip of cells and one of slices of different sizes,
    /// at `pixels_per_unit`.
    fn knight_sheet(pixels_per_unit: Option<f32>) -> SheetClips {
        let slices = ["stand", "swing", "lunge"].map(str::to_owned);
        SheetClips {
            texture: "sprites/knight.png".to_owned(),
            columns: 2,
            rows: 1,
            pixels_per_unit,
            slice_sizes: HashMap::from([
                ("stand".to_owned(), [16.0, 32.0]),
                ("swing".to_owned(), [32.0, 32.0]),
                ("lunge".to_owned(), [48.0, 16.0]),
            ]),
            clips: vec![
                SheetClip {
                    name: "idle".to_owned(),
                    frames: SheetFrames::Cells(vec![1]),
                    speed: 1.0 / FRAME_TIME,
                    looping: true,
                },
                SheetClip {
                    name: "attack".to_owned(),
                    frames: SheetFrames::Slices(slices.to_vec()),
                    speed: 1.0 / FRAME_TIME,
                    looping: false,
                },
            ],
        }
    }

    fn knight(pixels_per_unit: Option<f32>) -> Rc<TestNode> {
        set_loader(move |_| Ok(knight_sheet(pixels_per_unit)));
        let sprite = SpriteFields::new("sprites/knight.png".to_owned());
        sprite.frames.set("knight.frames".to_owned());
        Rc::new(TestNode {
            sprite: Some(sprite),
            ..TestNode::new("Knight")
        })
    }

    /// The slice, size and cells shown after each of `frames` frames.
    fn slices_shown(node: &Rc<TestNode>, frames: usize) -> Vec<(String, [f32; 2], [i32; 3])> {
        (0..frames)
            .map(|_| {
                advance::<TestHost>(node, FRAME_TIME);
                let look = sprite(node);
                let cells = [look.columns.get(), look.rows.get(), look.frame.get()];
                (
                    look.slice.get(),
                    [look.width.get(), look.height.get()],
                    cells,
                )
            })
            .collect()
    }

    fn hero() -> Rc<TestNode> {
        let reads = Rc::new(Cell::new(0));
        let counted = Rc::clone(&reads);
        set_loader(move |path| {
            counted.set(counted.get() + 1);
            match path {
                "hero.frames" => Ok(hero_sheet()),
                _ => Err("it does not exist".to_owned()),
            }
        });
        let sprite = SpriteFields::new("other.png".to_owned());
        sprite.frames.set("hero.frames".to_owned());
        Rc::new(TestNode {
            sprite: Some(sprite),
            ..TestNode::new("Hero")
        })
    }

    fn sprite(node: &TestNode) -> &SpriteFields<TestHost> {
        node.sprite.as_ref().expect("a sprite")
    }

    /// The frame shown after each of `frames` frames.
    fn frames_shown(node: &Rc<TestNode>, frames: usize) -> Vec<i32> {
        (0..frames)
            .map(|_| {
                advance::<TestHost>(node, FRAME_TIME);
                sprite(node).frame.get()
            })
            .collect()
    }

    #[test]
    fn sprites_take_the_image_and_cells_of_their_frames() {
        let hero = hero();

        advance::<TestHost>(&hero, FRAME_TIME);

        let look = sprite(&hero);
        assert_eq!(look.texture.get(), "sprites/hero.png");
        assert_eq!((look.columns.get(), look.rows.get()), (4, 2));
        assert!(!is_playing::<TestHost>(&hero));
    }

    #[test]
    fn looping_clips_go_round_their_frames() {
        let hero = hero();

        play::<TestHost>(&hero, "run");

        assert_eq!(frames_shown(&hero, 5), [4, 5, 6, 4, 5]);
        assert!(is_playing::<TestHost>(&hero));
        assert_eq!(animation::<TestHost>(&hero), "run");
    }

    #[test]
    fn clips_that_do_not_loop_stop_on_their_last_frame() {
        let hero = hero();

        play::<TestHost>(&hero, "attack");

        assert_eq!(frames_shown(&hero, 2), [1, 2]);
        assert!(is_playing::<TestHost>(&hero));
        assert_eq!(frames_shown(&hero, 2), [2, 2]);
        assert!(!is_playing::<TestHost>(&hero));
    }

    #[test]
    fn ended_clips_tell_the_sprite_once() {
        let hero = hero();
        play::<TestHost>(&hero, "attack");

        frames_shown(&hero, 2);
        assert_eq!(hero.calls(), Vec::<String>::new());
        frames_shown(&hero, 3);
        assert_eq!(hero.calls(), ["finished attack"]);

        play::<TestHost>(&hero, "run");
        frames_shown(&hero, 10);
        assert_eq!(hero.calls(), ["finished attack"]);
    }

    #[test]
    fn playing_the_clip_that_plays_does_not_restart_it() {
        let hero = hero();
        play::<TestHost>(&hero, "run");
        frames_shown(&hero, 2);

        play::<TestHost>(&hero, "run");
        assert_eq!(frames_shown(&hero, 1), [6]);

        play::<TestHost>(&hero, "attack");
        assert_eq!(frames_shown(&hero, 1), [1]);
    }

    #[test]
    fn stopped_clips_keep_their_frame_and_play_again_from_the_start() {
        let hero = hero();
        play::<TestHost>(&hero, "run");
        frames_shown(&hero, 2);

        stop::<TestHost>(&hero);
        assert_eq!(frames_shown(&hero, 2), [5, 5]);

        play::<TestHost>(&hero, "run");
        assert_eq!(frames_shown(&hero, 1), [4]);
    }

    #[test]
    fn missing_clips_and_files_stop_the_sprite_as_it_is() {
        let hero = hero();
        play::<TestHost>(&hero, "fly");

        assert_eq!(frames_shown(&hero, 1), [0]);
        assert!(!is_playing::<TestHost>(&hero));

        sprite(&hero).frames.set("missing.frames".to_owned());
        play::<TestHost>(&hero, "run");
        advance::<TestHost>(&hero, FRAME_TIME);
        assert_eq!(sprite(&hero).frame.get(), 0);
    }

    #[test]
    fn clips_of_slices_size_each_frame_by_the_pixels_per_unit() {
        let knight = knight(Some(16.0));

        play::<TestHost>(&knight, "attack");

        let shown = slices_shown(&knight, 3);
        assert_eq!(shown[0], ("stand".to_owned(), [1.0, 2.0], [1, 1, 0]));
        assert_eq!(shown[1], ("swing".to_owned(), [2.0, 2.0], [1, 1, 0]));
        assert_eq!(shown[2], ("lunge".to_owned(), [3.0, 1.0], [1, 1, 0]));
    }

    #[test]
    fn without_pixels_per_unit_slices_keep_the_scale_of_the_first() {
        let knight = knight(None);
        let look = sprite(&knight);
        look.width.set(0.5);
        look.height.set(1.0);

        play::<TestHost>(&knight, "attack");

        let sizes: Vec<[f32; 2]> = slices_shown(&knight, 3)
            .into_iter()
            .map(|(_, size, _)| size)
            .collect();
        assert_eq!(sizes, [[0.5, 1.0], [1.0, 1.0], [1.5, 0.5]]);
    }

    #[test]
    fn scripts_resize_a_slice_until_the_next_one() {
        let knight = knight(Some(16.0));
        play::<TestHost>(&knight, "attack");
        slices_shown(&knight, 1);

        sprite(&knight).width.set(5.0);
        stop::<TestHost>(&knight);
        let (_, kept, _) = slices_shown(&knight, 1).remove(0);

        assert_eq!(kept, [5.0, 2.0]);
    }

    #[test]
    fn clips_of_cells_leave_the_slice_and_cut_the_sheet_again() {
        let knight = knight(Some(16.0));
        play::<TestHost>(&knight, "attack");
        slices_shown(&knight, 1);

        play::<TestHost>(&knight, "idle");
        let (slice, _, cells) = slices_shown(&knight, 1).remove(0);

        assert_eq!((slice.as_str(), cells), ("", [2, 1, 1]));
    }

    #[test]
    fn slices_the_image_lacks_are_shown_by_name_keeping_the_size() {
        let mut sheet = knight_sheet(Some(16.0));
        sheet.slice_sizes.remove("swing");
        assert_eq!(sheet.unknown_slices().collect::<Vec<_>>(), ["swing"]);

        assert_eq!(slice_size(&sheet, [1.0, 2.0], None, "swing"), None);
        assert_eq!(
            slice_size(&sheet, [1.0, 2.0], None, "lunge"),
            Some([3.0, 1.0])
        );
    }

    #[test]
    fn long_looping_clips_keep_their_time_short() {
        let clip = &hero_sheet().clips[0];

        let (index, time) = clip_position(clip, 0.35);
        assert_eq!(index, 0);
        assert!((time - 0.05).abs() < 1e-5, "{time}");

        let (_, time) = clip_position(clip, 1000.0);
        assert!(time < 0.3, "{time}");
    }
}
