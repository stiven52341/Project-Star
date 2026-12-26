//! The interpreter's own tree of a program: what lowering builds and
//! running walks. Names are resolved, and conversions are written out, so
//! the two operands of an operation always hold values of the same type.

use std::collections::HashMap;
use std::sync::Arc;

use star_script::semantic::BuiltinMethod;

use crate::value::Value;

/// A whole lowered program: what a [`crate::Program`] shares with the
/// coroutines it starts and the threads of its `parallel` functions, so
/// it holds no value that belongs to one thread (see [`Literal`]).
#[derive(Debug)]
pub(crate) struct Code {
    pub(crate) functions: Vec<Function>,
    pub(crate) constructors: Vec<Constructor>,
    pub(crate) classes: Vec<Class>,
    /// What starts the program.
    pub(crate) entry: Entry,
    /// What a scene can build its nodes as, by the class name it writes:
    /// every class of the program but the engine's node classes, which
    /// the runtime names itself.
    pub(crate) scene_classes: HashMap<String, SceneClass>,
}

/// A class, as the nodes of a scene see it.
#[derive(Debug)]
pub(crate) struct SceneClass {
    /// What creates its objects for a scene, with `init()`; or why a
    /// scene cannot (the analysis's reason, as compiled).
    pub(crate) creation: Result<ConstructorId, String>,
    /// Its `export` fields and its bases', which a scene can set.
    pub(crate) exported: Vec<ExportedField>,
}

/// An `export` field, which a scene sets by its name.
#[derive(Debug)]
pub(crate) struct ExportedField {
    pub(crate) name: String,
    /// Its place in the row of script fields.
    pub(crate) position: usize,
    pub(crate) kind: ExportKind,
}

/// The types an `export` field can have.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ExportKind {
    Short,
    Int,
    BigInt,
    Float,
    Double,
    Bool,
    String,
    Color,
    Vec2,
    Vec3,
}

/// What starts a program.
#[derive(Debug)]
pub(crate) enum Entry {
    /// A console program: a call of `static func main()`, or its start as
    /// a coroutine if it is `async`.
    Main(Statement),
    /// A game: the constructor of the class that extends `Game`, whose
    /// object the engine plays, and the class's name, the title of its
    /// window (as compiled).
    Game {
        constructor: ConstructorId,
        title: Arc<str>,
    },
    /// A game without a `Game` class: a plain `Game` with the project's
    /// main scene, at `path`, in a window called `title` (the project's
    /// name), as compiled.
    Scene { path: Arc<str>, title: Arc<str> },
}

/// Position of a function in the program.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct FunctionId(pub(crate) usize);

/// Position of a class of the program, which its objects carry: the
/// engine classes the interpreter knows first, in the order of
/// [`EngineClass`], and then the program's own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ClassRef(pub(crate) usize);

/// The engine classes whose objects the interpreter can make, with their
/// fixed places among the classes: the runtime makes some of their objects
/// (a game's colors) without knowing the program.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum EngineClass {
    Color,
    Node,
    Camera2D,
    Game,
    Sprite,
    Light2D,
    Body,
    Sound,
    Node3D,
    Mesh,
    Light,
    Camera3D,
    Animator,
    TweenOptions,
    Bone2D,
    Model,
    SoundPlayer,
    Vec2,
    Vec3,
}

impl EngineClass {
    /// Every engine class the interpreter knows, in the order of their
    /// places.
    pub(crate) const ALL: [Self; 19] = [
        Self::Color,
        Self::Node,
        Self::Camera2D,
        Self::Game,
        Self::Sprite,
        Self::Light2D,
        Self::Body,
        Self::Sound,
        Self::Node3D,
        Self::Mesh,
        Self::Light,
        Self::Camera3D,
        Self::Animator,
        Self::TweenOptions,
        Self::Bone2D,
        Self::Model,
        Self::SoundPlayer,
        Self::Vec2,
        Self::Vec3,
    ];

    /// Its place among the classes.
    pub(crate) const fn class(self) -> ClassRef {
        ClassRef(self as usize)
    }

    /// The name StarScript gives it.
    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::Color => "Color",
            Self::Node => "Node",
            Self::Camera2D => "Camera2D",
            Self::Game => "Game",
            Self::Sprite => "Sprite",
            Self::Light2D => "Light2D",
            Self::Body => "Body",
            Self::Sound => "Sound",
            Self::Node3D => "Node3D",
            Self::Mesh => "Mesh",
            Self::Light => "Light",
            Self::Camera3D => "Camera3D",
            Self::Animator => "Animator",
            Self::TweenOptions => "TweenOptions",
            Self::Bone2D => "Bone2D",
            Self::Model => "Model",
            Self::SoundPlayer => "SoundPlayer",
            Self::Vec2 => "Vec2",
            Self::Vec3 => "Vec3",
        }
    }
}

/// Position of a constructor of a class of the program.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ConstructorId(pub(crate) usize);

/// What running needs to know about a class (an engine class's table is
/// empty: its methods are not functions of the program).
#[derive(Debug)]
pub(crate) struct Class {
    /// Its name, by which a reload finds it again (decision 76).
    pub(crate) name: Arc<str>,
    /// The script fields it declares itself, in order (none for an engine
    /// class): an object's row has those of its bases first.
    pub(crate) fields: Vec<FieldLayout>,
    /// The function of each method that objects run their own version
    /// of, by its place in the table.
    pub(crate) methods: Vec<FunctionId>,
    /// The class itself and its bases: what `is` accepts.
    pub(crate) ancestors: Vec<ClassRef>,
    /// The methods of the engine its objects run a script's version of
    /// (written in the class or a base), such as the `start` the engine
    /// calls once. Overrides of the engine's methods are never `async`.
    pub(crate) overrides: Vec<(EngineMethod, FunctionId)>,
    /// The methods an animation can call by name: public methods of its
    /// objects that run at once and take no arguments, each with the
    /// function its objects run (decision 79).
    pub(crate) callable: Vec<(Arc<str>, FunctionId)>,
    /// The `equals` its objects run, if a class of the program gives it
    /// (decision 92); else the engine's.
    pub(crate) equals: Option<FunctionId>,
    /// The `to_string()` its objects run, if a class of the program gives
    /// it; else the engine's.
    pub(crate) to_text: Option<FunctionId>,
}

impl Class {
    /// The script's version of the engine's `method`, if one was written.
    pub(crate) fn override_of(&self, method: EngineMethod) -> Option<FunctionId> {
        self.overrides
            .iter()
            .find(|(overridden, _)| *overridden == method)
            .map(|(_, function)| *function)
    }

    /// The function an animation runs for the method `name`, if it can.
    pub(crate) fn callable(&self, name: &str) -> Option<FunctionId> {
        self.callable
            .iter()
            .find(|(callable, _)| &**callable == name)
            .map(|(_, function)| *function)
    }
}

/// A field a class declares, as a reload sees it.
#[derive(Debug)]
pub(crate) struct FieldLayout {
    pub(crate) name: String,
    /// Whether it is public: what the default `to_string()` shows.
    pub(crate) public: bool,
    /// Its type, written as StarScript writes it: a reload keeps a value
    /// only for a field whose type is still the same.
    pub(crate) ty: String,
    /// What gives an object that never had the field its value: the value
    /// written in the class or the type's default value, without the
    /// object (field values cannot see it). `None` if only `init` gives
    /// it one.
    pub(crate) start: Option<Function>,
}

/// How objects of a class are built, in the two phases of the language.
#[derive(Debug)]
pub(crate) struct Constructor {
    /// The class of the objects it builds.
    pub(crate) class: ClassRef,
    /// How many locals it has: the parameters of `init` first.
    pub(crate) slots: usize,
    /// Before the object exists: the fields' values and the start of
    /// `init`, which put each field's value in its local.
    pub(crate) setup: Vec<Statement>,
    /// The local that holds the value of each field the class declares
    /// when the object is built, in order.
    pub(crate) fields: Vec<usize>,
    /// The constructor of the base, with its arguments (evaluated in this
    /// constructor's locals): it builds the object.
    pub(crate) base: Option<BaseConstructor>,
    /// The local that holds the object once it exists: `self`.
    pub(crate) self_slot: usize,
    /// The rest of `init`, with `self`.
    pub(crate) rest: Vec<Statement>,
}

/// The call of a base's constructor: `super.init(…)`, written or not.
#[derive(Debug)]
pub(crate) struct BaseConstructor {
    pub(crate) constructor: ConstructorRef,
    pub(crate) arguments: Vec<Expression>,
}

/// What builds an object.
#[derive(Debug, Clone, Copy)]
pub(crate) enum ConstructorRef {
    /// The constructor of a class of the program.
    Script(ConstructorId),
    /// An engine class's: it gives the object the runtime's fields of the
    /// class, and builds it.
    Engine(EngineClass),
}

/// Where a field of an object is.
#[derive(Debug, Clone, Copy)]
pub(crate) enum FieldRef {
    /// At this position of the object's row of script fields.
    Script(usize),
    /// Among the runtime's fields of its engine class.
    Engine(EngineField),
}

/// A field of an engine class, which the runtime keeps.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum EngineField {
    /// A field that is a vector of other fields (decision 93): read, a
    /// new vector with their values; written, its components go to them.
    Vector(VectorProperty),
    /// `r`, `g`, `b` and `a` of `Color`.
    Red,
    Green,
    Blue,
    Alpha,
    /// `name`, `x`, `y`, `rotation`, `scale_x` and `scale_y` of `Node`.
    Name,
    X,
    Y,
    Rotation,
    ScaleX,
    ScaleY,
    /// `tags` of `Node`: the interpreter's list, which the runtime reads.
    Tags,
    /// `visible` of `Node`.
    Visible,
    /// `animations` of `Animator`: the file of its animations.
    Animations,
    /// `states` of `Animator`: the file of its state machine.
    States,
    /// `length` of `Bone2D`.
    Length,
    /// `file` of `Model`.
    ModelFile,
    /// `sound` of `SoundPlayer`: the file it plays.
    SoundFile,
    /// `play_on_start` of `SoundPlayer`.
    PlayOnStart,
    /// `group` of `Sound` and `SoundPlayer`: the group of sounds it plays in.
    SoundGroup,
    /// `spatial`, `near` and `far` of `SoundPlayer`.
    Spatial,
    Near,
    Far,
    /// `body` of `Node`.
    Body,
    /// `view_height` and `main` of `Camera2D` (`main` of `Camera3D` too).
    ViewHeight,
    Main,
    /// `follow`, `smoothing`, `follow_x` and `follow_y` of `Camera2D` and
    /// `Camera3D`.
    Follow,
    Smoothing,
    FollowX,
    FollowY,
    /// `dead_zone_width`, `dead_zone_height` and the `limit_` fields of
    /// `Camera2D`.
    DeadZoneWidth,
    DeadZoneHeight,
    LimitLeft,
    LimitRight,
    LimitBottom,
    LimitTop,
    /// `z`, `pitch`, `yaw` and `scale_z` of `Node3D`.
    Z,
    Pitch,
    Yaw,
    ScaleZ,
    /// `projection`, `fov`, `size`, `oblique_angle` and `oblique_depth`
    /// of `Camera3D`.
    Projection,
    Fov,
    Size,
    ObliqueAngle,
    ObliqueDepth,
    /// `follow_z`, `distance`, `turn_speed`, `mouse_sensitivity`, `min_pitch`,
    /// `max_pitch` and the `_action` fields of `Camera3D`.
    FollowZ,
    Distance,
    TurnSpeed,
    MouseSensitivity,
    MinPitch,
    MaxPitch,
    LeftAction,
    RightAction,
    UpAction,
    DownAction,
    /// `metallic` and `roughness` of `Mesh` (its other fields are those of
    /// `Sprite` and `Body`).
    Metallic,
    Roughness,
    /// `tiling_x` and `tiling_y` of `Mesh`: how many times its image fits
    /// across it.
    TilingX,
    TilingY,
    /// `texture`, `width`, `height`, `layer`, `pixelated` and `color` of
    /// `Sprite` (`color` of `Light2D` too, `width` and `height` of
    /// `Body`).
    Texture,
    Width,
    Height,
    Layer,
    Pixelated,
    Tint,
    /// `columns`, `rows` and `frame` of `Sprite`: its sprite sheet; and
    /// `frames`, the file of its animations.
    Columns,
    Rows,
    Frame,
    Frames,
    /// `region_x`, `region_y`, `region_width` and `region_height` of
    /// `Sprite`: the part of its image it shows, in pixels.
    RegionX,
    RegionY,
    RegionWidth,
    RegionHeight,
    /// `slice` of `Sprite`: the slice of its image it shows.
    Slice,
    /// `anchor_x` and `anchor_y` of `Sprite`: the point of it placed at
    /// its node.
    AnchorX,
    AnchorY,
    /// `kind`, `intensity`, `range`, `angle` and `blend` of `Light2D`
    /// (`kind` of `Body` too).
    Kind,
    Intensity,
    Range,
    Angle,
    Blend,
    /// `shadows` and `shadow_resolution` of `Light`.
    Shadows,
    ShadowResolution,
    /// The fields of `Body` beyond `kind`, `width` and `height` (`offset_x`
    /// and `offset_y` are `Mesh`'s too: how far its image is moved).
    Shape,
    Radius,
    Depth,
    OffsetX,
    OffsetY,
    OffsetZ,
    GravityScale,
    Friction,
    Bounciness,
    Density,
    MaxSlope,
    StepHeight,
    VelocityX,
    VelocityY,
    VelocityZ,
    FixedRotation,
    Sensor,
    /// `volume` and `looping` of `Sound`.
    Volume,
    Looping,
    /// `delay`, `back` and `repeats` of `TweenOptions`.
    Delay,
    Back,
    Repeats,
    /// `background`, `camera`, `camera_3d`, `ambient` and `ambient_2d` of
    /// `Game`.
    Background,
    Camera,
    Camera3D,
    Ambient,
    Ambient2D,
}

/// A static method of the engine that reads the runtime.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum EngineMethod {
    /// `Input.is_down(action)`.
    IsDown,
    /// `Input.just_pressed(action)`.
    JustPressed,
    /// `Input.just_released(action)`.
    JustReleased,
    /// `Input.strength(action)`.
    Strength,
    /// `Input.axis(negative, positive)`.
    Axis,
    /// `Input.vector(left, right, up, down)`.
    InputVector,
    /// `Input.pointer_x()`.
    PointerX,
    /// `Input.pointer_y()`.
    PointerY,
    /// `Input.has_pointer()`.
    HasPointer,
    /// `Input.mouse_motion()`.
    MouseMotion,
    /// `Input.capture_mouse(captured)`.
    CaptureMouse,
    /// `Input.is_mouse_captured()`.
    IsMouseCaptured,
    /// `game.quit()`, with the game as its argument.
    Quit,
    /// `game.add_child(node)`, with the game and the node as arguments.
    AddChild,
    /// `start()` of a node or the game, with its receiver: the engine's
    /// does nothing.
    Start,
    /// `update(delta)` of a node or the game, with its receiver: the
    /// engine's does nothing.
    Update,
    /// A method of `Node`, with the node first.
    Node(NodeMethod),
    /// `Scene.load(path)`.
    LoadScene,
    /// `Scene.find_by_name(name)`, in the tree of the game being played.
    FindInGame,
    /// `Scene.find_by_tag(tag)`, in the tree of the game being played.
    FindTaggedInGame,
    /// `Scene.camera()`, of the game being played.
    GameCamera,
    /// `Scene.camera_3d()`, of the game being played.
    GameCamera3D,
    /// `Body.circle`, `rectangle`, `capsule`, `sphere` or `box`.
    NewBody(BodyShape),
    /// A method of `Body`, with the body first.
    Body(BodyMethod),
    /// `Sound.load(path)`.
    LoadSound,
    /// A method of `Sound`, with the sound first.
    Sound(SoundMethod),
    /// `equals(other)` of an engine class, with the object first: the
    /// same components for vectors and colors, else the same object.
    Equals,
    /// `to_string()` of an engine class, with the object first.
    ToText,
    /// `copy()` of an engine class, with the object first.
    Copy,
    /// A method of `Vec2` or `Vec3`, with the vector first.
    Vector(VectorMethod),
    /// `Audio.volume()`.
    Volume,
    /// `Audio.set_volume(volume)`.
    SetVolume,
    /// `Debug.show_fps(shown)`.
    ShowFps,
    /// `Audio.group_volume(group)` and `Audio.set_group_volume(group, volume)`.
    GroupVolume,
    SetGroupVolume,
}

/// A field of an engine class that is a vector of its `float` fields.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum VectorProperty {
    /// `position` of `Node`: `x` and `y`.
    Position,
    /// `scale` of `Node`: `scale_x` and `scale_y`.
    Scale,
    /// `position_3d` of `Node3D`: `x`, `y` and `z`.
    Position3D,
    /// `scale_3d` of `Node3D`: `scale_x`, `scale_y` and `scale_z`.
    Scale3D,
    /// `velocity` of `Body`: `velocity_x` and `velocity_y`.
    Velocity,
    /// `velocity_3d` of `Body`: `velocity_x`, `velocity_y` and `velocity_z`.
    Velocity3D,
    /// `tiling` of `Mesh`: `tiling_x` and `tiling_y`.
    Tiling,
    /// `offset` of `Mesh`: `offset_x` and `offset_y`.
    TextureOffset,
}

impl VectorProperty {
    /// The fields it is made of, in the order of the vector's components.
    pub(crate) const fn components(self) -> &'static [EngineField] {
        match self {
            Self::Position => &[EngineField::X, EngineField::Y],
            Self::Scale => &[EngineField::ScaleX, EngineField::ScaleY],
            Self::Position3D => &[EngineField::X, EngineField::Y, EngineField::Z],
            Self::Scale3D => &[
                EngineField::ScaleX,
                EngineField::ScaleY,
                EngineField::ScaleZ,
            ],
            Self::Velocity => &[EngineField::VelocityX, EngineField::VelocityY],
            Self::Velocity3D => &[
                EngineField::VelocityX,
                EngineField::VelocityY,
                EngineField::VelocityZ,
            ],
            Self::Tiling => &[EngineField::TilingX, EngineField::TilingY],
            Self::TextureOffset => &[EngineField::OffsetX, EngineField::OffsetY],
        }
    }
}

/// A method of `Vec2` or `Vec3` that the runtime's fields of vectors run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum VectorMethod {
    Length,
    LengthSquared,
    Normalized,
    Dot,
    DistanceTo,
    Lerp,
    Angle,
    Rotated,
    Cross,
}

impl VectorMethod {
    /// The method of vectors called `name`.
    pub(crate) fn named(name: &str) -> Option<Self> {
        Some(match name {
            "length" => Self::Length,
            "length_squared" => Self::LengthSquared,
            "normalized" => Self::Normalized,
            "dot" => Self::Dot,
            "distance_to" => Self::DistanceTo,
            "lerp" => Self::Lerp,
            "angle" => Self::Angle,
            "rotated" => Self::Rotated,
            "cross" => Self::Cross,
            _ => return None,
        })
    }
}

/// The shape a static method of `Body` makes a body of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BodyShape {
    Circle,
    Rectangle,
    Capsule,
    Sphere,
    Box,
    Mesh,
}

/// A method of `Body` that the runtime's fields of bodies run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BodyMethod {
    ApplyImpulse,
    ApplyImpulse3D,
    Touching,
    JustTouched,
    JustSeparated,
    OnFloor,
    OnWall,
    OnCeiling,
}

/// A method of `Sound` that the runtime's fields of sounds run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SoundMethod {
    Play,
    Stop,
    IsPlaying,
}

/// How a method of the engine is called.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum EngineCall {
    /// A static method, such as `Input.is_down(action)`.
    Static,
    /// A method of an object (the first argument): an object whose class
    /// overrides it runs the script's version, as compiled. With `?.`, a
    /// `null` object gives `null` and the other arguments do not run.
    Object { null_safe: bool },
    /// `super.method(…)`: the engine's version, whatever `self` overrides.
    Base,
}

/// A method of `Node` (or `Node3D`) that the runtime's functions of nodes
/// run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum NodeMethod {
    AddChild,
    Remove,
    Parent,
    Children,
    FindChild,
    HasTag,
    FindByName,
    FindByTag,
    GlobalX,
    GlobalY,
    GlobalRotation,
    GlobalPosition,
    SetGlobalPosition,
    SetGlobalRotation,
    Translate,
    TranslateGlobal,
    Rotate,
    LookAt,
    GlobalZ,
    GlobalPosition3D,
    SetGlobalPosition3D,
    Translate3D,
    TranslateGlobal3D,
    /// `stop_tweens`.
    StopTweens,
    /// `play`, `stop`, `is_playing`, `animation` and the event
    /// `animation_finished` of `Sprite` (the event of `Animator` too).
    Play,
    Stop,
    IsPlaying,
    Animation,
    AnimationFinished,
    /// `play`, `stop`, `is_playing` and `animation` of `Animator`.
    AnimatorPlay,
    AnimatorStop,
    AnimatorIsPlaying,
    AnimatorAnimation,
    /// `set_value`, `set_flag`, `trigger` and `state` of `Animator`: its
    /// state machine.
    SetValue,
    SetFlag,
    Trigger,
    State,
    /// `play`, `stop` and `is_playing` of `SoundPlayer`.
    PlayerPlay,
    PlayerStop,
    PlayerIsPlaying,
    /// `shake` of `Camera2D` and `Camera3D`.
    Shake,
}

impl NodeMethod {
    /// The method of `Node` called `name`, if the runtime runs it.
    pub(crate) fn named(name: &str) -> Option<Self> {
        Some(match name {
            "add_child" => Self::AddChild,
            "remove" => Self::Remove,
            "parent" => Self::Parent,
            "children" => Self::Children,
            "find_child" => Self::FindChild,
            "has_tag" => Self::HasTag,
            "find_by_name" => Self::FindByName,
            "find_by_tag" => Self::FindByTag,
            "global_x" => Self::GlobalX,
            "global_y" => Self::GlobalY,
            "global_rotation" => Self::GlobalRotation,
            "global_position" => Self::GlobalPosition,
            "set_global_position" => Self::SetGlobalPosition,
            "set_global_rotation" => Self::SetGlobalRotation,
            "translate" => Self::Translate,
            "translate_global" => Self::TranslateGlobal,
            "rotate" => Self::Rotate,
            "look_at" => Self::LookAt,
            "global_z" => Self::GlobalZ,
            "global_position_3d" => Self::GlobalPosition3D,
            "set_global_position_3d" => Self::SetGlobalPosition3D,
            "translate_3d" => Self::Translate3D,
            "translate_global_3d" => Self::TranslateGlobal3D,
            "stop_tweens" => Self::StopTweens,
            _ => return None,
        })
    }

    /// The method of `Sprite` called `name`, if the runtime runs it.
    pub(crate) fn of_sprite(name: &str) -> Option<Self> {
        Some(match name {
            "play" => Self::Play,
            "stop" => Self::Stop,
            "is_playing" => Self::IsPlaying,
            "animation" => Self::Animation,
            "animation_finished" => Self::AnimationFinished,
            _ => return None,
        })
    }

    /// The method of `Camera2D` or `Camera3D` called `name`, if the runtime
    /// runs it.
    pub(crate) fn of_camera(name: &str) -> Option<Self> {
        (name == "shake").then_some(Self::Shake)
    }

    /// The method of `SoundPlayer` called `name`.
    pub(crate) fn of_sound_player(name: &str) -> Option<Self> {
        Some(match name {
            "play" => Self::PlayerPlay,
            "stop" => Self::PlayerStop,
            "is_playing" => Self::PlayerIsPlaying,
            _ => return None,
        })
    }

    /// The method of `Animator` called `name`, if the runtime runs it.
    pub(crate) fn of_animator(name: &str) -> Option<Self> {
        Some(match name {
            "play" => Self::AnimatorPlay,
            "stop" => Self::AnimatorStop,
            "is_playing" => Self::AnimatorIsPlaying,
            "animation" => Self::AnimatorAnimation,
            "animation_finished" => Self::AnimationFinished,
            "set_value" => Self::SetValue,
            "set_flag" => Self::SetFlag,
            "trigger" => Self::Trigger,
            "state" => Self::State,
            _ => return None,
        })
    }
}

/// Which function a call of a method of an object runs.
#[derive(Debug, Clone, Copy)]
pub(crate) enum MethodTarget {
    /// The version of the object's class: the function at this place of
    /// its class's table.
    Overridable(usize),
    /// Always this function: `private` methods.
    Direct(FunctionId),
}

/// A static function, a method of objects (whose first local is `self`),
/// or the value of a constant.
#[derive(Debug)]
pub(crate) struct Function {
    /// How many locals it has: its parameters first, in order.
    pub(crate) slots: usize,
    /// Its statements.
    pub(crate) body: Vec<Statement>,
}

/// One step of a function.
#[derive(Debug)]
pub(crate) enum Statement {
    /// Puts a value in a local: a declaration or an assignment.
    Store { slot: usize, value: Expression },
    /// Evaluates an expression for its effects, such as a call.
    Evaluate(Expression),
    /// `list[index] = value`, or `list[index] op= value` with the
    /// operator: the list, the index, the element (for `op=`) and then the
    /// value are evaluated, in that order.
    SetElement {
        list: Expression,
        index: Expression,
        operator: Option<Arithmetic>,
        value: Expression,
    },
    /// `object.field = value`, or `object.field op= value` with the
    /// operator: the object, the field (for `op=`) and then the value are
    /// evaluated, in that order.
    SetField {
        object: Expression,
        field: FieldRef,
        operator: Option<Arithmetic>,
        value: Expression,
    },
    /// `if`; `else if` is an `if` alone in the else branch.
    If {
        condition: Expression,
        then_branch: Vec<Statement>,
        else_branch: Vec<Statement>,
    },
    /// `while`.
    While {
        condition: Expression,
        body: Vec<Statement>,
    },
    /// `for slot in start..end`, both ends integers of the same type,
    /// evaluated once before the first repetition.
    ForRange {
        slot: usize,
        start: Expression,
        end: Expression,
        body: Vec<Statement>,
    },
    /// `for slot in list`: goes through the elements the list has when
    /// the loop starts.
    ForEach {
        slot: usize,
        list: Expression,
        body: Vec<Statement>,
    },
    /// `return`, with its value already converted to the function's type.
    Return(Option<Expression>),
    /// `break`.
    Break,
    /// `continue`.
    Continue,
    /// A statement with an `await` inside, which only the runner of
    /// coroutines can run: it may stop there and go on in another frame.
    Waits(Box<Statement>),
}

/// A read of a field or `var` that a check (`!= null`, `is`) narrowed: a
/// call since the check may have changed it, which is a runtime error.
#[derive(Debug)]
pub(crate) struct Recheck {
    /// The read.
    pub(crate) value: Expression,
    /// The field or `var`, for the error.
    pub(crate) name: String,
    /// The class the check proved, after `is`; else it is only not `null`.
    pub(crate) class: Option<ClassRef>,
}

/// A piece of code that produces a value.
#[derive(Debug)]
pub(crate) enum Expression {
    /// A value known before running: a literal.
    Constant(Literal),
    /// The value of a local.
    Local(usize),
    /// A number converted to another number type, as Rust's `as` does;
    /// `null` stays `null` (an `int?` read as a `bigint?`).
    Convert {
        value: Box<Expression>,
        to: NumberType,
    },
    /// `-value`; integers wrap around.
    Negate(Box<Expression>),
    /// `!value`.
    Not(Box<Expression>),
    /// `value!`: the value, a runtime error if it is `null`.
    NotNull(Box<Expression>),
    /// A field or `var` read where a check proved what it is.
    Rechecked(Box<Recheck>),
    /// `left operator right` between numbers of one type, or `+` of texts.
    Arithmetic {
        operator: Arithmetic,
        left: Box<Expression>,
        right: Box<Expression>,
    },
    /// `<`, `<=`, `>` or `>=` between values of one type.
    Compare {
        operator: Comparison,
        left: Box<Expression>,
        right: Box<Expression>,
    },
    /// `left == right`, as StarScript compares values: objects with the
    /// `equals` of their class (decision 92).
    Equal(Box<Expression>, Box<Expression>),
    /// Whether two objects are the same one: the `equals` a class gets
    /// unless it writes its own.
    SameObject(Box<Expression>, Box<Expression>),
    /// An object's class and public fields: the `to_string()` a class gets
    /// unless it writes its own.
    DefaultText(Box<Expression>),
    /// A new object of the class of an object, with the same values in its
    /// fields: the `copy()` a class gets unless it writes its own.
    DefaultCopy(Box<Expression>),
    /// What a call of `copy()` through a subclass gave, which must be of
    /// that class (named `name`): a runtime error if not.
    CopyOfClass {
        copy: Box<Expression>,
        class: ClassRef,
        name: String,
    },
    /// `left && right`: the right side only runs if the left one holds.
    And(Box<Expression>, Box<Expression>),
    /// `left || right`: the right side only runs if the left one fails.
    Or(Box<Expression>, Box<Expression>),
    /// Runs the first expression for its effects and gives the second:
    /// a constant read through an object, which still evaluates the object.
    Then(Box<Expression>, Box<Expression>),
    /// A call of a static function, with its arguments already converted
    /// to the types of its parameters.
    Call {
        function: FunctionId,
        arguments: Vec<Expression>,
    },
    /// A call of a method of an object, with its arguments already
    /// converted; with `?.`, a `null` object gives `null` and the
    /// arguments do not run.
    CallMethod {
        target: MethodTarget,
        receiver: Box<Expression>,
        arguments: Vec<Expression>,
        null_safe: bool,
    },
    /// `Class(arguments)`: a new object.
    Construct {
        constructor: ConstructorRef,
        arguments: Vec<Expression>,
    },
    /// A field of the object; with `?.`, a `null` object gives `null`.
    Field {
        object: Box<Expression>,
        field: FieldRef,
        null_safe: bool,
    },
    /// `value is Class`: whether the value is an object of the class or
    /// of a subclass (`null` is not).
    IsInstance {
        value: Box<Expression>,
        class: ClassRef,
    },
    /// `value as Subclass`: the object if it is one, else `null`.
    Downcast {
        value: Box<Expression>,
        class: ClassRef,
    },
    /// `Time.now()`: the seconds of the game so far, from the clock of
    /// `star_script_runtime` that the compiled game reads too.
    Now,
    /// `Time.delta()`: the seconds of the frame going on, from the same
    /// clock.
    Delta,
    /// `Debug.print(text)`.
    Print(Box<Expression>),
    /// A method of the engine, such as `Input.is_down(action)`, with its
    /// arguments (the object first, for a method of objects).
    Engine {
        method: EngineMethod,
        arguments: Vec<Expression>,
        call: EngineCall,
    },
    /// `[a, b, c]`: a new list.
    List(Vec<Expression>),
    /// `list[index]`.
    Index {
        list: Box<Expression>,
        index: Box<Expression>,
    },
    /// `value ?? fallback`: the fallback only runs if the value is `null`.
    Coalesce(Box<Expression>, Box<Expression>),
    /// A method of a basic type or list, such as `abs()` or `push(value)`;
    /// with `?.`, a `null` receiver gives `null` and the argument does not
    /// run.
    Builtin {
        method: BuiltinMethod,
        receiver: Box<Expression>,
        argument: Option<Box<Expression>>,
        null_safe: bool,
    },
    /// A call of an `async` method written alone: it starts as a
    /// coroutine, which runs until its first wait, and gives nothing.
    Start(Box<Coroutine>),
    /// `await call`: runs the coroutine as part of the one that waits for
    /// it, and gives its value.
    Await(Box<Coroutine>),
    /// An expression with an `await` inside (but not an `await` itself),
    /// which only the runner of coroutines can evaluate.
    Waits(Box<Expression>),
}

/// A value written in the program. Unlike a [`Value`], it can never be a
/// list or an object, which belong to the thread that runs them: the tree
/// is shared between threads.
#[derive(Debug, Clone)]
pub(crate) enum Literal {
    Null,
    Short(i16),
    Int(i32),
    BigInt(i64),
    Float(f32),
    Double(f64),
    Bool(bool),
    String(Arc<str>),
}

impl Literal {
    /// The value it stands for: a text shares the literal's.
    pub(crate) fn value(&self) -> Value {
        match self {
            Self::Null => Value::Null,
            Self::Short(value) => Value::Short(*value),
            Self::Int(value) => Value::Int(*value),
            Self::BigInt(value) => Value::BigInt(*value),
            Self::Float(value) => Value::Float(*value),
            Self::Double(value) => Value::Double(*value),
            Self::Bool(value) => Value::Bool(*value),
            Self::String(text) => Value::String(Arc::clone(text)),
        }
    }
}

/// A call of an `async` method or a `parallel` function, before it is
/// started or awaited.
#[derive(Debug)]
pub(crate) enum Coroutine {
    /// A static `async` function, with its arguments already converted.
    Call {
        function: FunctionId,
        arguments: Vec<Expression>,
    },
    /// An `async` method of an object; with `?.`, a `null` object starts
    /// nothing and the arguments do not run.
    Method {
        target: MethodTarget,
        receiver: Box<Expression>,
        arguments: Vec<Expression>,
        null_safe: bool,
    },
    /// A `parallel` function, with its arguments already converted: it
    /// runs on another thread, with copies of them.
    Parallel {
        function: FunctionId,
        arguments: Vec<Expression>,
    },
    /// `Time.wait(seconds)`.
    Wait(Box<Expression>),
    /// `Time.next_frame()`.
    NextFrame,
    /// A tween of a node (`tween`, `tween_by`, `tween_color` or
    /// `tween_with`): the node, then the arguments of the method.
    /// With `?.`, a `null` node starts nothing and the arguments do not
    /// run.
    Tween {
        goal: TweenGoal,
        receiver: Box<Expression>,
        arguments: Vec<Expression>,
        null_safe: bool,
    },
}

/// Which tween method a [`Coroutine::Tween`] is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TweenGoal {
    /// `tween`: to a decimal.
    To,
    /// `tween_by`: by a decimal.
    By,
    /// `tween_color`: to a color.
    Color,
    /// `tween_with`: to a decimal, with `TweenOptions`.
    With,
}

impl TweenGoal {
    /// The tween method called `name`, if it is one.
    pub(crate) fn named(name: &str) -> Option<Self> {
        Some(match name {
            "tween" => Self::To,
            "tween_by" => Self::By,
            "tween_color" => Self::Color,
            "tween_with" => Self::With,
            _ => return None,
        })
    }
}

/// The number types of StarScript.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum NumberType {
    Short,
    Int,
    BigInt,
    Float,
    Double,
}

/// The arithmetic operators.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Arithmetic {
    Add,
    Subtract,
    Multiply,
    Divide,
    Remainder,
}

/// The order comparisons.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Comparison {
    Less,
    LessEqual,
    Greater,
    GreaterEqual,
}
