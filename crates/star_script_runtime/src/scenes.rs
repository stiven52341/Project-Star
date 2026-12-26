//! The scenes StarScript's `Scene.load` reads.
//!
//! Reading a `.scene` file needs the engine, which this crate cannot depend
//! on, and the generated `Scene` class only uses this crate, so console
//! programs keep working without the engine. So a game registers a loader
//! when it starts ([`set_loader`]), which reads files through the engine and
//! describes their nodes with the plain types of this module; [`load`] calls
//! it and keeps each result, so a scene used many times (a bullet, an enemy)
//! is read once. The game runs on one thread, so all of it is per thread.

use std::cell::RefCell;
use std::collections::HashMap;
use std::io::Write as _;
use std::rc::Rc;

/// One node of a scene, as the objects of the game are built from it. What
/// the file does not write is `None`, so it keeps the value the object's
/// `init` gave it.
#[derive(Debug, Clone, PartialEq)]
pub struct SceneNode {
    /// Its name.
    pub name: String,
    /// The StarScript class it is built as; `None` for a plain `Node`, or a
    /// `Sprite` if it shows an image.
    pub class: Option<String>,
    /// Its tags, which `find_by_tag` looks for.
    pub tags: Vec<String>,
    /// Whether it, and its children, are drawn.
    pub visible: bool,
    /// Position of its parent in the scene's list; only the root, the first
    /// node, has none.
    pub parent: Option<usize>,
    /// Where it is, relative to its parent.
    pub transform: Option<SceneTransform>,
    /// The image it shows; only `Sprite` objects can show one.
    pub sprite: Option<SceneSprite>,
    /// Its physics body: of the 3D physics if the node is placed in 3D.
    pub body: Option<SceneBody>,
    /// Where it is in 3D, relative to its parent; only `Node3D` objects can
    /// be placed so.
    pub transform_3d: Option<SceneTransform3D>,
    /// The mesh it shows; only `Mesh` objects can show one.
    pub mesh: Option<SceneMesh>,
    /// The light it shines; only `Light` objects can shine one.
    pub light: Option<SceneLight>,
    /// The light it shines on the sprites; only `Light2D` objects can
    /// shine one.
    pub light_2d: Option<SceneLight>,
    /// The bone it is; only `Bone2D` objects can be one.
    pub bone: Option<SceneBone>,
    /// The asset path of the 3D model it shows; only `Model` objects can
    /// show one.
    pub model: Option<String>,
    /// The sound it plays; only `SoundPlayer` objects can play one.
    pub sound_player: Option<SceneSoundPlayer>,
    /// The 2D camera it is; only `Camera2D` objects can be one.
    pub camera: Option<SceneCamera>,
    /// The 3D camera it is; only `Camera3D` objects can be one.
    pub camera_3d: Option<SceneCamera3D>,
    /// The animations it plays; only `Animator` objects can play them.
    pub animator: Option<SceneAnimator>,
    /// The values of the `export` fields of its class, by name.
    pub fields: Vec<(String, crate::scene_fields::SceneValue)>,
}

/// The animations a [`SceneNode`] plays, as an `Animator`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SceneAnimator {
    /// Asset path of the `.anim` file.
    pub animations: String,
    /// The animation it plays from the start; empty for none.
    pub animation: String,
    /// Asset path of the `.states` file of its machine; empty for none.
    pub states: String,
}

/// The bone a [`SceneNode`] is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SceneBone {
    /// How far it reaches along its rotation, in world units.
    pub length: f32,
}

/// The 2D camera a [`SceneNode`] is.
#[derive(Debug, Clone, PartialEq)]
pub struct SceneCamera {
    /// World units shown from the bottom to the top of the window.
    pub view_height: f32,
    /// Whether the game is seen from it once it enters the game's tree.
    pub main: bool,
    /// The name of the node it follows; none if empty.
    pub follow: String,
    /// The seconds it takes to go about two thirds of the way to it.
    pub smoothing: f32,
    /// How far to the right and above that node it stays.
    pub follow_offset: [f32; 2],
    /// The width and height of the zone where that node moves without
    /// dragging the camera.
    pub dead_zone: [f32; 2],
    /// What its view never goes past.
    pub limits: SceneCameraLimits,
}

/// The sides of the level a [`SceneCamera`] never shows past; `None` where
/// it is free.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct SceneCameraLimits {
    /// The least `x`.
    pub left: Option<f32>,
    /// The greatest `x`.
    pub right: Option<f32>,
    /// The least `y`.
    pub bottom: Option<f32>,
    /// The greatest `y`.
    pub top: Option<f32>,
}

/// The 3D camera a [`SceneNode`] is.
#[derive(Debug, Clone, PartialEq)]
pub struct SceneCamera3D {
    /// How it flattens the world: `"perspective"`, `"orthographic"` or
    /// `"oblique"`.
    pub projection: String,
    /// How wide it sees from the bottom to the top in perspective, in
    /// radians.
    pub fov: f32,
    /// World units it shows from the bottom to the top of the window in
    /// the parallel projections.
    pub size: f32,
    /// Which way the oblique projection draws depth, in radians from the
    /// right towards the top.
    pub oblique_angle: f32,
    /// How far the oblique projection moves farther things, for each unit
    /// of depth.
    pub oblique_depth: f32,
    /// Whether the game is seen from it once it enters the game's tree.
    pub main: bool,
    /// What it follows and turns around.
    pub orbit: SceneOrbit,
}

/// How a [`SceneCamera3D`] turns around the node it follows.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SceneOrbit {
    /// The name of that node; it follows nothing while empty.
    pub follow: String,
    /// How far from it the camera stays.
    pub distance: f32,
    /// The seconds it takes to go about two thirds of the way to it.
    pub smoothing: f32,
    /// How far from the node the point it looks at is.
    pub offset: [f32; 3],
    /// The radians its actions turn it in a second.
    pub turn_speed: f32,
    /// The radians the captured mouse turns it for each unit it moves.
    pub mouse_sensitivity: f32,
    /// The least and the greatest pitch it follows with.
    pub pitches: [f32; 2],
    /// The actions that make it look left, right, up and down.
    pub actions: [String; 4],
}

/// Where a [`SceneNode`] is in 3D, relative to its parent.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SceneTransform3D {
    /// Position along x.
    pub x: f32,
    /// Position along y.
    pub y: f32,
    /// Position along z.
    pub z: f32,
    /// Rotation around x, in radians.
    pub pitch: f32,
    /// Rotation around y, in radians.
    pub yaw: f32,
    /// Rotation around z, in radians.
    pub roll: f32,
    /// Scale along x.
    pub scale_x: f32,
    /// Scale along y.
    pub scale_y: f32,
    /// Scale along z.
    pub scale_z: f32,
}

/// The mesh a [`SceneNode`] shows, with the words and values of
/// StarScript's `Mesh`. Every size is given, also those its shape does not
/// use.
#[derive(Debug, Clone, PartialEq)]
pub struct SceneMesh {
    /// `"cube"`, `"sphere"` or `"plane"`.
    pub shape: String,
    /// Of cubes and planes.
    pub width: f32,
    /// Of cubes.
    pub height: f32,
    /// Of cubes and planes.
    pub depth: f32,
    /// Of spheres.
    pub radius: f32,
    /// Red, green, blue and opacity, from `0.0` to `1.0`.
    pub color: [f32; 4],
    /// How metallic the surface is.
    pub metallic: f32,
    /// How rough the surface is.
    pub roughness: f32,
    /// Asset path of its image; empty for none.
    pub texture: String,
    /// Whether the image's pixels are kept sharp.
    pub pixelated: bool,
    /// How many times the image fits across the mesh, along each of its
    /// texture coordinates.
    pub tiling: [f32; 2],
    /// How far the image is moved, after tiling.
    pub offset: [f32; 2],
}

/// The light a [`SceneNode`] shines, with the words and values of
/// StarScript's `Light`.
#[derive(Debug, Clone, PartialEq)]
pub struct SceneLight {
    /// `"directional"`, `"point"` or `"spot"`.
    pub kind: String,
    /// Red, green, blue and opacity, from `0.0` to `1.0`.
    pub color: [f32; 4],
    /// How bright it is.
    pub intensity: f32,
    /// How far a point light or a spot reaches.
    pub range: f32,
    /// From a spot's axis to the edge of its cone, in radians.
    pub angle: f32,
    /// How much of a spot's cone fades, from 0 to 1.
    pub blend: f32,
    /// Whether it casts shadows; `None` follows the project's.
    pub shadows: Option<bool>,
    /// How many texels wide its shadow map is; `None` follows the
    /// project's.
    pub shadow_resolution: Option<i32>,
}

/// Where a [`SceneNode`] is, relative to its parent.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SceneTransform {
    /// Horizontal position.
    pub x: f32,
    /// Vertical position.
    pub y: f32,
    /// Rotation in radians, counterclockwise.
    pub rotation: f32,
    /// Horizontal scale.
    pub scale_x: f32,
    /// Vertical scale.
    pub scale_y: f32,
}

/// The image a [`SceneNode`] shows.
#[derive(Debug, Clone, PartialEq)]
pub struct SceneSprite {
    /// Asset path of the image.
    pub texture: String,
    /// Width in world units.
    pub width: f32,
    /// Height in world units.
    pub height: f32,
    /// Sprites in higher layers are drawn on top of lower ones.
    pub layer: i32,
    /// Whether the pixels are kept sharp.
    pub pixelated: bool,
    /// Red, green, blue and opacity, from `0.0` to `1.0`.
    pub color: [f32; 4],
    /// How many cells wide its image is.
    pub columns: i32,
    /// How many cells tall its image is.
    pub rows: i32,
    /// The cell shown, counted from the top-left one, row by row.
    pub frame: i32,
    /// Asset path of the `.frames` file of its animations; empty for none.
    pub frames: String,
    /// The part of the image shown, in pixels: `[x, y, width, height]`
    /// from its top-left corner; a width or height of 0 shows all of it.
    pub region: [i32; 4],
    /// The slice of the image shown instead of `region`; empty for none.
    pub slice: String,
    /// The point of the sprite placed at its node, from `[0, 0]` (its
    /// bottom-left corner) to `[1, 1]` (its top-right one).
    pub anchor: [f32; 2],
    /// The clip of `frames` it plays from the start; empty for none.
    pub animation: String,
}

/// The sound a [`SceneNode`] plays, as a `SoundPlayer`.
#[derive(Debug, Clone, PartialEq)]
pub struct SceneSoundPlayer {
    /// The asset path of its sound file.
    pub sound: String,
    /// How loud: 1 as recorded.
    pub volume: f32,
    /// Whether it starts again when it ends.
    pub looping: bool,
    /// Whether it plays when it starts.
    pub play_on_start: bool,
    /// The group of sounds it plays in; empty for none.
    pub group: String,
    /// Whether it is heard from where it is.
    pub spatial: bool,
    /// Its `near` and `far`.
    pub reach: [f32; 2],
}

/// The physics body of a [`SceneNode`], with the words and values of
/// StarScript's `Body`. Every size is given, also those its shape does not
/// use.
#[derive(Debug, Clone, PartialEq)]
pub struct SceneBody {
    /// `"dynamic"`, `"static"`, `"kinematic"` or `"character"`.
    pub kind: String,
    /// `"circle"`, `"rectangle"` or `"capsule"` in 2D; `"sphere"`, `"box"`,
    /// `"capsule"` or `"mesh"` in 3D.
    pub shape: String,
    /// Of circles, spheres and capsules.
    pub radius: f32,
    /// Of rectangles and boxes.
    pub width: f32,
    /// Of rectangles, boxes and capsules.
    pub height: f32,
    /// Of boxes.
    pub depth: f32,
    /// Where the shape's center is from the node (`z` is left out in 2D).
    pub offset: [f32; 3],
    /// How much gravity pulls it.
    pub gravity_scale: f32,
    /// Whether collisions never turn it.
    pub fixed_rotation: bool,
    /// How hard it is to slide over.
    pub friction: f32,
    /// How much it bounces.
    pub bounciness: f32,
    /// Mass per square world unit.
    pub density: f32,
    /// The steepest slope a character stands on, in radians.
    pub max_slope: f32,
    /// The highest step a character climbs.
    pub step_height: f32,
    /// Whether it only detects what overlaps it.
    pub sensor: bool,
}

/// Reads the scene at an asset path, or explains why it cannot.
type Loader = Box<dyn Fn(&str) -> Result<Vec<SceneNode>, String>>;

/// A loaded scene, or `None` if it could not be loaded.
type Loaded = Option<Rc<[SceneNode]>>;

thread_local! {
    static LOADER: RefCell<Option<Loader>> = const { RefCell::new(None) };
    static LOADED: RefCell<HashMap<String, Loaded>> = RefCell::new(HashMap::new());
}

/// Sets how scenes are read. Called once, before the game is created.
pub fn set_loader(loader: impl Fn(&str) -> Result<Vec<SceneNode>, String> + 'static) {
    LOADER.with(|current| {
        if let Ok(mut current) = current.try_borrow_mut() {
            *current = Some(Box::new(loader));
        }
        LOADED.with(|loaded| {
            if let Ok(mut loaded) = loaded.try_borrow_mut() {
                loaded.clear();
            }
        });
    });
}

/// The nodes of the scene at `path`, parents first. `None` if it cannot be
/// loaded: the reason is written once to the error output, and the game
/// goes on. Each path is read only the first time.
#[must_use]
pub fn load(path: &str) -> Option<Rc<[SceneNode]>> {
    if let Some(loaded) = LOADED.with(|loaded| loaded.borrow().get(path).cloned()) {
        return loaded;
    }
    let result = LOADER.with(|loader| match &*loader.borrow() {
        Some(loader) => loader(path),
        None => Err("scenes can only be loaded while a game runs".to_owned()),
    });
    let loaded = match result {
        Ok(nodes) if !nodes.is_empty() => Some(Rc::from(nodes)),
        Ok(_) => {
            warn(path, "it has no nodes");
            None
        }
        Err(reason) => {
            warn(path, &reason);
            None
        }
    };
    LOADED.with(|cache| {
        cache.borrow_mut().insert(path.to_owned(), loaded.clone());
    });
    loaded
}

/// Marks the scene at `path` as one that cannot be loaded, because its
/// nodes could not be built (e.g. a class that does not exist): the reason
/// is written once, and [`load`] gives `None` for it from then on.
pub fn reject(path: &str, reason: &str) {
    warn(path, reason);
    LOADED.with(|cache| {
        cache.borrow_mut().insert(path.to_owned(), None);
    });
}

fn warn(path: &str, reason: &str) {
    // Nothing can be reported if the error output itself fails.
    let _ = writeln!(
        std::io::stderr(),
        "warning: cannot load the scene \"{path}\": {reason}"
    );
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::*;

    fn node(name: &str, parent: Option<usize>) -> SceneNode {
        SceneNode {
            name: name.to_owned(),
            class: None,
            tags: Vec::new(),
            visible: true,
            parent,
            transform: None,
            sprite: None,
            body: None,
            transform_3d: None,
            mesh: None,
            light: None,
            light_2d: None,
            bone: None,
            model: None,
            sound_player: None,
            camera: None,
            camera_3d: None,
            animator: None,
            fields: Vec::new(),
        }
    }

    #[test]
    fn without_a_game_no_scene_loads() {
        // Each test runs on its own thread, so no loader is set here.
        assert!(load("levels/one.scene").is_none());
    }

    #[test]
    fn scenes_are_read_once() {
        let reads = Rc::new(Cell::new(0));
        let counter = Rc::clone(&reads);
        set_loader(move |path| {
            counter.set(counter.get() + 1);
            Ok(vec![node(path, None), node("Child", Some(0))])
        });

        let first = load("levels/one.scene").unwrap();
        let second = load("levels/one.scene").unwrap();

        assert_eq!(first[0].name, "levels/one.scene");
        assert_eq!(first.len(), 2);
        assert!(Rc::ptr_eq(&first, &second));
        assert_eq!(reads.get(), 1);
    }

    #[test]
    fn failures_are_reported_once() {
        let reads = Rc::new(Cell::new(0));
        let counter = Rc::clone(&reads);
        set_loader(move |_| {
            counter.set(counter.get() + 1);
            Err("missing".to_owned())
        });

        assert!(load("nothing.scene").is_none());
        assert!(load("nothing.scene").is_none());
        assert_eq!(reads.get(), 1);
    }

    #[test]
    fn rejected_scenes_are_not_loaded_again() {
        set_loader(|path| Ok(vec![node(path, None)]));
        assert!(load("broken.scene").is_some());

        reject("broken.scene", "there is no class \"Rokc\"");

        assert!(load("broken.scene").is_none());
    }

    #[test]
    fn empty_scenes_are_not_loaded() {
        set_loader(|_| Ok(Vec::new()));

        assert!(load("empty.scene").is_none());
    }
}
