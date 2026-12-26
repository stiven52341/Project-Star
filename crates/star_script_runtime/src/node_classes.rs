//! The fields of the engine's node classes beyond `Node` and `Node3D`
//! (those are in [`crate::nodes`]), with their first values, shared by
//! every way of running StarScript.

use std::cell::{Cell, RefCell};
use std::f32::consts::{FRAC_PI_3, FRAC_PI_4, FRAC_PI_6};

use crate::Field;
use crate::image_settings::ImageStart;
use crate::machines::MachineRun;
use crate::nodes::Host;
use crate::shake::Shake;

/// A sprite's anchor until it is given another: its middle.
const CENTER: f32 = 0.5;

/// The fields of a `Sprite`: the image it shows and how.
pub struct SpriteFields<H: Host> {
    /// `texture`: the asset path of the image.
    pub texture: Field<String>,
    /// `width`
    pub width: Field<f32>,
    /// `height`
    pub height: Field<f32>,
    /// `layer`: sprites of higher layers are drawn over the others.
    pub layer: Field<i32>,
    /// `pixelated`
    pub pixelated: Field<bool>,
    /// `color`: what the image is tinted with.
    pub color: Field<H::Color>,
    /// `columns`: how many cells wide the image is, as a sprite sheet.
    pub columns: Field<i32>,
    /// `rows`: how many cells tall the image is, as a sprite sheet.
    pub rows: Field<i32>,
    /// `frame`: the cell shown, counted from the top-left one, row by row.
    pub frame: Field<i32>,
    /// `frames`: the asset path of the `.frames` file of its animations;
    /// empty for none.
    pub frames: Field<String>,
    /// `region_x`: pixels from the image's left side to the part shown.
    pub region_x: Field<i32>,
    /// `region_y`: pixels from the image's top side to the part shown.
    pub region_y: Field<i32>,
    /// `region_width`: width in pixels of the part shown; 0 shows the
    /// whole image.
    pub region_width: Field<i32>,
    /// `region_height`: height in pixels of the part shown; 0 shows the
    /// whole image.
    pub region_height: Field<i32>,
    /// `slice`: the name of the slice of its image shown instead of the
    /// region, while the image has one so called; empty for none.
    pub slice: Field<String>,
    /// `anchor_x`: the point of the sprite placed at its node, across, from
    /// 0 (its left side) to 1 (its right side).
    pub anchor_x: Field<f32>,
    /// `anchor_y`: the point of the sprite placed at its node, up, from 0
    /// (its bottom) to 1 (its top).
    pub anchor_y: Field<f32>,
    /// The clip playing, or the last one played; empty before any.
    pub(crate) animation: Field<String>,
    /// Whether `animation` is playing.
    pub(crate) playing: Cell<bool>,
    /// Seconds `animation` has played.
    pub(crate) clip_time: Cell<f32>,
}

impl<H: Host> SpriteFields<H> {
    /// A sprite of 1 by 1 showing the whole `texture` as it is, centered,
    /// in layer 0; while a game runs, as the settings of its image say
    /// instead.
    #[must_use]
    pub fn new(texture: String) -> Self {
        let start = crate::image_settings::start_of(&texture);
        let sprite = Self {
            texture: Field::new(texture),
            width: Field::new(1.0),
            height: Field::new(1.0),
            layer: Field::new(0),
            pixelated: Field::new(false),
            color: Field::new(white::<H>()),
            columns: Field::new(1),
            rows: Field::new(1),
            frame: Field::new(0),
            frames: Field::new(String::new()),
            region_x: Field::new(0),
            region_y: Field::new(0),
            region_width: Field::new(0),
            region_height: Field::new(0),
            slice: Field::new(String::new()),
            anchor_x: Field::new(CENTER),
            anchor_y: Field::new(CENTER),
            animation: Field::new(String::new()),
            playing: Cell::new(false),
            clip_time: Cell::new(0.0),
        };
        if let Some(start) = start {
            sprite.start_as(start);
        }
        sprite
    }

    /// `copy()`'s fields of the sprite: the same values now, its own color,
    /// and the clip it plays, at the same time.
    #[must_use]
    pub fn copy(&self) -> Self {
        Self {
            texture: Field::new(self.texture.get()),
            width: Field::new(self.width.get()),
            height: Field::new(self.height.get()),
            layer: Field::new(self.layer.get()),
            pixelated: Field::new(self.pixelated.get()),
            columns: Field::new(self.columns.get()),
            rows: Field::new(self.rows.get()),
            frame: Field::new(self.frame.get()),
            frames: Field::new(self.frames.get()),
            region_x: Field::new(self.region_x.get()),
            region_y: Field::new(self.region_y.get()),
            region_width: Field::new(self.region_width.get()),
            region_height: Field::new(self.region_height.get()),
            slice: Field::new(self.slice.get()),
            anchor_x: Field::new(self.anchor_x.get()),
            anchor_y: Field::new(self.anchor_y.get()),
            animation: Field::new(self.animation.get()),
            color: Field::new(copied_color::<H>(&self.color.get())),
            playing: Cell::new(self.playing.get()),
            clip_time: Cell::new(self.clip_time.get()),
        }
    }

    /// Gives the sprite how its image's settings start it.
    fn start_as(&self, start: ImageStart) {
        self.pixelated.set(start.pixelated);
        if let Some([width, height]) = start.size {
            self.width.set(width);
            self.height.set(height);
        }
        let [anchor_x, anchor_y] = start.anchor;
        self.anchor_x.set(anchor_x);
        self.anchor_y.set(anchor_y);
    }
}

/// The fields of a `Camera2D`: how much of the world it shows, whether it
/// becomes the game's camera when it enters the game's tree, the node it
/// follows and what its view never goes past (see [`crate::cameras`]).
pub struct Camera2dFields {
    /// `view_height`, in world units.
    pub view_height: Field<f32>,
    /// `main`
    pub main: Field<bool>,
    /// `follow`: the name of the node it follows; none while empty.
    pub follow: Field<String>,
    /// `smoothing`: the seconds it takes to go about two thirds of the way
    /// to that node; it stays on it at 0.
    pub smoothing: Field<f32>,
    /// `follow_x`: how far to the right of the node it stays.
    pub follow_x: Field<f32>,
    /// `follow_y`: how far above the node it stays.
    pub follow_y: Field<f32>,
    /// `dead_zone_width`: how wide the zone in the middle of the view is
    /// where the node moves without dragging the camera.
    pub dead_zone_width: Field<f32>,
    /// `dead_zone_height`: how tall that zone is.
    pub dead_zone_height: Field<f32>,
    /// `limit_left`: the least `x` its view shows; `None` for no limit.
    pub limit_left: Field<Option<f32>>,
    /// `limit_right`: the greatest `x` its view shows.
    pub limit_right: Field<Option<f32>>,
    /// `limit_bottom`: the least `y` its view shows.
    pub limit_bottom: Field<Option<f32>>,
    /// `limit_top`: the greatest `y` its view shows.
    pub limit_top: Field<Option<f32>>,
    /// Its shake: what `shake` starts.
    pub shake: Shake,
    /// Where following left it in the world, once it has followed.
    pub(crate) followed_to: Cell<Option<[f32; 2]>>,
}

impl Camera2dFields {
    /// `copy()`'s fields of the camera: the same values now.
    #[must_use]
    pub fn copy(&self) -> Self {
        Self {
            view_height: Field::new(self.view_height.get()),
            main: Field::new(self.main.get()),
            follow: Field::new(self.follow.get()),
            smoothing: Field::new(self.smoothing.get()),
            follow_x: Field::new(self.follow_x.get()),
            follow_y: Field::new(self.follow_y.get()),
            dead_zone_width: Field::new(self.dead_zone_width.get()),
            dead_zone_height: Field::new(self.dead_zone_height.get()),
            limit_left: Field::new(self.limit_left.get()),
            limit_right: Field::new(self.limit_right.get()),
            limit_bottom: Field::new(self.limit_bottom.get()),
            limit_top: Field::new(self.limit_top.get()),
            shake: Shake::new(),
            followed_to: Cell::new(None),
        }
    }

    /// Showing 2 units of height, not the main camera, following nothing and
    /// without limits.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            view_height: Field::new(2.0),
            main: Field::new(false),
            follow: Field::new(String::new()),
            smoothing: Field::new(0.0),
            follow_x: Field::new(0.0),
            follow_y: Field::new(0.0),
            dead_zone_width: Field::new(0.0),
            dead_zone_height: Field::new(0.0),
            limit_left: Field::new(None),
            limit_right: Field::new(None),
            limit_bottom: Field::new(None),
            limit_top: Field::new(None),
            shake: Shake::new(),
            followed_to: Cell::new(None),
        }
    }
}

impl Default for Camera2dFields {
    fn default() -> Self {
        Self::new()
    }
}

/// The fields of a `Light2D` or a `Light`: the kind of light it shines,
/// its color, how bright it is, how far it reaches and the cone of spots.
pub struct LightFields<H: Host> {
    /// `kind`
    pub kind: Field<String>,
    /// `color`
    pub color: Field<H::Color>,
    /// `intensity`
    pub intensity: Field<f32>,
    /// `range`
    pub range: Field<f32>,
    /// `angle`: half the cone of a spot, in radians.
    pub angle: Field<f32>,
    /// `blend`: how soft the cone's edge is.
    pub blend: Field<f32>,
    /// `shadows`: whether a `Light` casts shadows (a `Light2D` has none);
    /// `None` follows the project's (decision 100).
    pub shadows: Field<Option<bool>>,
    /// `shadow_resolution`: how many texels wide a `Light`'s shadow map
    /// is; `None` follows the project's.
    pub shadow_resolution: Field<Option<i32>>,
}

/// How far a new `Light2D` reaches, in world units.
const LIGHT_2D_RANGE: f32 = 3.0;
/// How far a new `Light` reaches, in world units.
const LIGHT_3D_RANGE: f32 = 10.0;
/// How soft the edge of a new spot's cone is.
const SPOT_BLEND: f32 = 0.2;

impl<H: Host> LightFields<H> {
    /// A white `Light2D` of the kind `kind`.
    #[must_use]
    pub fn new_2d(kind: String) -> Self {
        Self::new(kind, LIGHT_2D_RANGE)
    }

    /// A white `Light` of the kind `kind`.
    #[must_use]
    pub fn new_3d(kind: String) -> Self {
        Self::new(kind, LIGHT_3D_RANGE)
    }

    /// `copy()`'s fields of the light: the same values now, its own color.
    #[must_use]
    pub fn copy(&self) -> Self {
        Self {
            kind: Field::new(self.kind.get()),
            intensity: Field::new(self.intensity.get()),
            range: Field::new(self.range.get()),
            angle: Field::new(self.angle.get()),
            blend: Field::new(self.blend.get()),
            shadows: Field::new(self.shadows.get()),
            shadow_resolution: Field::new(self.shadow_resolution.get()),
            color: Field::new(copied_color::<H>(&self.color.get())),
        }
    }

    fn new(kind: String, range: f32) -> Self {
        Self {
            kind: Field::new(kind),
            color: Field::new(white::<H>()),
            intensity: Field::new(1.0),
            range: Field::new(range),
            angle: Field::new(FRAC_PI_6),
            blend: Field::new(SPOT_BLEND),
            shadows: Field::new(None),
            shadow_resolution: Field::new(None),
        }
    }
}

/// The fields of a `Mesh`: the shape it shows, its sizes and its surface.
pub struct MeshFields<H: Host> {
    /// `shape`
    pub shape: Field<String>,
    /// `width`
    pub width: Field<f32>,
    /// `height`
    pub height: Field<f32>,
    /// `depth`
    pub depth: Field<f32>,
    /// `radius`
    pub radius: Field<f32>,
    /// `color`
    pub color: Field<H::Color>,
    /// `metallic`
    pub metallic: Field<f32>,
    /// `roughness`
    pub roughness: Field<f32>,
    /// `texture`: the asset path of its image; empty for none.
    pub texture: Field<String>,
    /// `pixelated`
    pub pixelated: Field<bool>,
    /// `tiling_x`: how many times the image fits across the mesh, along
    /// its first texture coordinate.
    pub tiling_x: Field<f32>,
    /// `tiling_y`: the same along the second.
    pub tiling_y: Field<f32>,
    /// `offset_x`: how far the image is moved along its first texture
    /// coordinate, after tiling.
    pub offset_x: Field<f32>,
    /// `offset_y`: the same along the second.
    pub offset_y: Field<f32>,
}

/// How rough the surface of a new mesh is.
const MESH_ROUGHNESS: f32 = 0.5;
/// The radius of a new round mesh, so it is 1 across.
const MESH_RADIUS: f32 = 0.5;

impl<H: Host> MeshFields<H> {
    /// `copy()`'s fields of the mesh: the same values now, its own color.
    #[must_use]
    pub fn copy(&self) -> Self {
        Self {
            shape: Field::new(self.shape.get()),
            width: Field::new(self.width.get()),
            height: Field::new(self.height.get()),
            depth: Field::new(self.depth.get()),
            radius: Field::new(self.radius.get()),
            metallic: Field::new(self.metallic.get()),
            roughness: Field::new(self.roughness.get()),
            texture: Field::new(self.texture.get()),
            pixelated: Field::new(self.pixelated.get()),
            tiling_x: Field::new(self.tiling_x.get()),
            tiling_y: Field::new(self.tiling_y.get()),
            offset_x: Field::new(self.offset_x.get()),
            offset_y: Field::new(self.offset_y.get()),
            color: Field::new(copied_color::<H>(&self.color.get())),
        }
    }

    /// A white `shape` of 1 by 1 by 1, without an image.
    #[must_use]
    pub fn new(shape: String) -> Self {
        Self {
            shape: Field::new(shape),
            width: Field::new(1.0),
            height: Field::new(1.0),
            depth: Field::new(1.0),
            radius: Field::new(MESH_RADIUS),
            color: Field::new(white::<H>()),
            metallic: Field::new(0.0),
            roughness: Field::new(MESH_ROUGHNESS),
            texture: Field::new(String::new()),
            pixelated: Field::new(false),
            tiling_x: Field::new(1.0),
            tiling_y: Field::new(1.0),
            offset_x: Field::new(0.0),
            offset_y: Field::new(0.0),
        }
    }
}

/// A new `Camera3D`'s projection: distant things look smaller.
const PERSPECTIVE: &str = "perspective";
/// World units a new `Camera3D` shows from the bottom to the top in the
/// parallel projections.
const PARALLEL_VIEW_SIZE: f32 = 10.0;
/// How far a new `Camera3D` moves farther things in the oblique
/// projection: half their depth, the cabinet view.
const OBLIQUE_DEPTH: f32 = 0.5;

/// How far from the node it follows a new `Camera3D` stays.
const ORBIT_DISTANCE: f32 = 5.0;
/// Radians a new `Camera3D` turns in a second around what it follows.
const ORBIT_TURN_SPEED: f32 = 2.5;
/// Radians a new `Camera3D` turns around what it follows for each unit the
/// captured mouse moves: half a turn in about a thousand pixels.
const ORBIT_MOUSE_SENSITIVITY: f32 = 0.003;
/// The pitches a new `Camera3D` turns between around what it follows: from
/// seeing it almost from above (80 degrees) to seeing it from below (30).
const ORBIT_PITCHES: [f32; 2] = [-1.4, 0.5];

/// The fields of a `Camera3D`: how it flattens the world, how much it
/// sees, whether it becomes the game's 3D camera when it enters the game's
/// tree, and the node it follows and turns around (see [`crate::cameras`]).
pub struct Camera3dFields {
    /// `projection`: `"perspective"`, `"orthographic"` or `"oblique"`.
    pub projection: Field<String>,
    /// `fov`: the field of view in perspective, in radians.
    pub fov: Field<f32>,
    /// `size`: the world units the parallel projections show from the
    /// bottom to the top.
    pub size: Field<f32>,
    /// `oblique_angle`: which way the oblique projection draws depth, in
    /// radians from the right towards the top.
    pub oblique_angle: Field<f32>,
    /// `oblique_depth`: how far the oblique projection moves farther
    /// things, for each unit of depth.
    pub oblique_depth: Field<f32>,
    /// `main`
    pub main: Field<bool>,
    /// `follow`: the name of the node it looks at and turns around; none
    /// while empty.
    pub follow: Field<String>,
    /// `distance`: how far from that node it stays.
    pub distance: Field<f32>,
    /// `smoothing`: the seconds it takes to go about two thirds of the way
    /// to that node; it stays with it at 0.
    pub smoothing: Field<f32>,
    /// `follow_x`: how far along x of the node the point it looks at is.
    pub follow_x: Field<f32>,
    /// `follow_y`: how far above the node that point is.
    pub follow_y: Field<f32>,
    /// `follow_z`: how far along z of the node that point is.
    pub follow_z: Field<f32>,
    /// `turn_speed`: the radians its actions turn it in a second.
    pub turn_speed: Field<f32>,
    /// `mouse_sensitivity`: the radians it turns for each unit the mouse
    /// moves, while the game has it captured.
    pub mouse_sensitivity: Field<f32>,
    /// `min_pitch`: the least pitch it follows with, the most from above.
    pub min_pitch: Field<f32>,
    /// `max_pitch`: the greatest pitch it follows with, the most from below.
    pub max_pitch: Field<f32>,
    /// `left_action`: the action that makes it look to the left.
    pub left_action: Field<String>,
    /// `right_action`: the action that makes it look to the right.
    pub right_action: Field<String>,
    /// `up_action`: the action that makes it look up.
    pub up_action: Field<String>,
    /// `down_action`: the action that makes it look down.
    pub down_action: Field<String>,
    /// Its shake: what `shake` starts.
    pub shake: Shake,
    /// The point of the world following left it looking at, once it has
    /// followed.
    pub(crate) looked_at: Cell<Option<[f32; 3]>>,
}

impl Camera3dFields {
    /// `copy()`'s fields of the camera: the same values now.
    #[must_use]
    pub fn copy(&self) -> Self {
        Self {
            projection: Field::new(self.projection.read(String::clone)),
            fov: Field::new(self.fov.get()),
            size: Field::new(self.size.get()),
            oblique_angle: Field::new(self.oblique_angle.get()),
            oblique_depth: Field::new(self.oblique_depth.get()),
            main: Field::new(self.main.get()),
            follow: Field::new(self.follow.get()),
            distance: Field::new(self.distance.get()),
            smoothing: Field::new(self.smoothing.get()),
            follow_x: Field::new(self.follow_x.get()),
            follow_y: Field::new(self.follow_y.get()),
            follow_z: Field::new(self.follow_z.get()),
            turn_speed: Field::new(self.turn_speed.get()),
            mouse_sensitivity: Field::new(self.mouse_sensitivity.get()),
            min_pitch: Field::new(self.min_pitch.get()),
            max_pitch: Field::new(self.max_pitch.get()),
            left_action: Field::new(self.left_action.get()),
            right_action: Field::new(self.right_action.get()),
            up_action: Field::new(self.up_action.get()),
            down_action: Field::new(self.down_action.get()),
            shake: Shake::new(),
            looked_at: Cell::new(None),
        }
    }

    /// Seeing 60 degrees in perspective (and, in the parallel projections,
    /// 10 units high, with depth drawn at 45 degrees half as long), not
    /// the main camera and following nothing.
    #[must_use]
    pub fn new() -> Self {
        let [min_pitch, max_pitch] = ORBIT_PITCHES;
        Self {
            projection: Field::new(PERSPECTIVE.to_owned()),
            fov: Field::new(FRAC_PI_3),
            size: Field::new(PARALLEL_VIEW_SIZE),
            oblique_angle: Field::new(FRAC_PI_4),
            oblique_depth: Field::new(OBLIQUE_DEPTH),
            main: Field::new(false),
            follow: Field::new(String::new()),
            distance: Field::new(ORBIT_DISTANCE),
            smoothing: Field::new(0.0),
            follow_x: Field::new(0.0),
            follow_y: Field::new(0.0),
            follow_z: Field::new(0.0),
            turn_speed: Field::new(ORBIT_TURN_SPEED),
            mouse_sensitivity: Field::new(ORBIT_MOUSE_SENSITIVITY),
            min_pitch: Field::new(min_pitch),
            max_pitch: Field::new(max_pitch),
            left_action: Field::new("look_left".to_owned()),
            right_action: Field::new("look_right".to_owned()),
            up_action: Field::new("look_up".to_owned()),
            down_action: Field::new("look_down".to_owned()),
            shake: Shake::new(),
            looked_at: Cell::new(None),
        }
    }
}

impl Default for Camera3dFields {
    fn default() -> Self {
        Self::new()
    }
}

/// The fields of a `Model`: the glTF file it shows (decision 83).
pub struct ModelFields {
    /// `file`: the asset path of its `.glb` or `.gltf`.
    pub file: Field<String>,
}

impl ModelFields {
    /// `copy()`'s fields of the model: the same file.
    #[must_use]
    pub fn copy(&self) -> Self {
        Self {
            file: Field::new(self.file.get()),
        }
    }

    /// A model of the file at `file`.
    #[must_use]
    pub const fn new(file: String) -> Self {
        Self {
            file: Field::new(file),
        }
    }
}

/// How long a new `Bone2D` is, in world units.
const BONE_LENGTH: f32 = 0.5;

/// The fields of a `Bone2D`: a joint of a cut-out character (decision 82).
pub struct BoneFields {
    /// `length`: how far it reaches along its rotation, in world units.
    pub length: Field<f32>,
}

impl BoneFields {
    /// `copy()`'s fields of the bone: the same length now.
    #[must_use]
    pub fn copy(&self) -> Self {
        Self {
            length: Field::new(self.length.get()),
        }
    }

    /// A bone of the length bones start with.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            length: Field::new(BONE_LENGTH),
        }
    }
}

impl Default for BoneFields {
    fn default() -> Self {
        Self::new()
    }
}

/// The most animations an animator shows at once: two a state blends,
/// and two of the state it fades from.
pub const MAX_SHOWN_CLIPS: usize = 4;

/// An animation an animator showed in its last frame, at a time and
/// weighing in a mix: what poses the skeleton of a `Model` it animates.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShownClip {
    /// The animation, as a position in its file.
    pub index: usize,
    /// Seconds into it.
    pub time: f32,
    /// How much it weighs against the others.
    pub weight: f32,
}

/// The time an animator has shown before showing any: below every call's.
pub(crate) const BEFORE_START: f32 = -1.0;

/// The fields of an `Animator`: the `.anim` file of its animations, and
/// the one it plays.
pub struct AnimatorFields {
    /// `animations`: the asset path of the `.anim` file; empty for none.
    pub animations: Field<String>,
    /// `states`: the asset path of the `.states` file of the machine that
    /// chooses its animations; empty for none.
    pub states: Field<String>,
    /// What its state machine is doing.
    pub(crate) machine: RefCell<MachineRun>,
    /// The animations it showed in its last frame, for the skeleton of a
    /// `Model` it animates.
    pub(crate) shown_clips: Cell<[Option<ShownClip>; MAX_SHOWN_CLIPS]>,
    /// The animation playing, or the last one played; empty before any.
    pub(crate) animation: Field<String>,
    /// Whether `animation` is playing.
    pub(crate) playing: Cell<bool>,
    /// Seconds `animation` has played.
    pub(crate) time: Cell<f32>,
    /// The time of `animation` shown in the last frame, so the calls
    /// between it and the next are made; below zero before the first.
    pub(crate) shown: Cell<f32>,
}

impl AnimatorFields {
    /// `copy()`'s fields of the animator: the same files, and the animation
    /// it plays at the same time; its state machine starts again, as when
    /// it enters a game.
    #[must_use]
    pub fn copy(&self) -> Self {
        Self {
            animations: Field::new(self.animations.get()),
            states: Field::new(self.states.get()),
            animation: Field::new(self.animation.get()),
            machine: RefCell::new(MachineRun::new()),
            shown_clips: Cell::new(self.shown_clips.get()),
            playing: Cell::new(self.playing.get()),
            time: Cell::new(self.time.get()),
            shown: Cell::new(self.shown.get()),
        }
    }

    /// An animator without animations, playing nothing.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            animations: Field::new(String::new()),
            states: Field::new(String::new()),
            machine: RefCell::new(MachineRun::new()),
            shown_clips: Cell::new([None; MAX_SHOWN_CLIPS]),
            animation: Field::new(String::new()),
            playing: Cell::new(false),
            time: Cell::new(0.0),
            shown: Cell::new(BEFORE_START),
        }
    }
}

impl Default for AnimatorFields {
    fn default() -> Self {
        Self::new()
    }
}

/// A new color with the channels of `color`: a node's copy does not share
/// its colors with the node.
fn copied_color<H: Host>(color: &H::Color) -> H::Color {
    let [r, g, b, a] = H::channels(color);
    H::color(r, g, b, a)
}

fn white<H: Host>() -> H::Color {
    H::color(1.0, 1.0, 1.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_host::TestHost;

    #[test]
    fn new_nodes_start_white_and_unscaled() {
        let sprite = SpriteFields::<TestHost>::new("ship.png".to_owned());
        let mesh = MeshFields::<TestHost>::new("sphere".to_owned());

        assert_eq!(sprite.texture.get(), "ship.png");
        assert_eq!(sprite.color.get(), [1.0; 4]);
        assert_eq!(mesh.color.get(), [1.0; 4]);
        assert!((mesh.radius.get() - 0.5).abs() < f32::EPSILON);
    }

    #[test]
    fn lights_of_2d_reach_less_than_lights_of_3d() {
        let flat = LightFields::<TestHost>::new_2d("point".to_owned());
        let deep = LightFields::<TestHost>::new_3d("point".to_owned());

        assert!((flat.range.get() - 3.0).abs() < f32::EPSILON);
        assert!((deep.range.get() - 10.0).abs() < f32::EPSILON);
        assert_eq!(flat.kind.get(), "point");
    }

    #[test]
    fn new_cameras_are_not_main() {
        assert!(!Camera2dFields::new().main.get());
        assert!(!Camera3dFields::new().main.get());
        assert!((Camera2dFields::new().view_height.get() - 2.0).abs() < f32::EPSILON);
    }
}
