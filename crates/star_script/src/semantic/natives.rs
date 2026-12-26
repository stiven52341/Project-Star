//! What the language provides without declaring it: native classes and the
//! methods of basic types and lists.

use super::{
    ClassId, ClassInfo, ClassOrigin, ClassTable, ConstantInfo, ConstructorInfo, Execution,
    FieldInfo, InspectorHints, MethodInfo, ParameterInfo, Type,
};
use crate::Span;

/// Names of the basic types; they cannot be used as class names.
pub const BASIC_TYPE_NAMES: [&str; 7] = [
    "short", "int", "bigint", "float", "double", "bool", "string",
];

/// The basic type called `name`.
#[must_use]
pub fn basic_type(name: &str) -> Option<Type> {
    match name {
        "short" => Some(Type::Short),
        "int" => Some(Type::Int),
        "bigint" => Some(Type::BigInt),
        "float" => Some(Type::Float),
        "double" => Some(Type::Double),
        "bool" => Some(Type::Bool),
        "string" => Some(Type::String),
        _ => None,
    }
}

/// Name of the engine class that games extend.
pub const GAME_CLASS: &str = "Game";

/// Name of the engine class that reads the game's input actions.
pub const INPUT_CLASS: &str = "Input";

/// Name of the engine class of the objects of a game's scene tree.
pub const NODE_CLASS: &str = "Node";

/// Name of the engine class of the nodes that show an image.
pub const SPRITE_CLASS: &str = "Sprite";

/// Name of the engine class of the nodes the game is seen from.
pub const CAMERA_CLASS: &str = "Camera2D";

/// Name of the engine class of the nodes placed in 3D.
pub const NODE_3D_CLASS: &str = "Node3D";

/// Name of the engine class of the 3D nodes that show a mesh.
pub const MESH_CLASS: &str = "Mesh";

/// Name of the engine class of the 3D nodes that shine a light.
pub const LIGHT_CLASS: &str = "Light";

/// Name of the engine class of the 2D nodes that light the sprites.
pub const LIGHT_2D_CLASS: &str = "Light2D";

/// Name of the engine class of the 3D nodes the game is seen from.
pub const CAMERA_3D_CLASS: &str = "Camera3D";

/// Name of the engine class of the nodes that play keyframe animations.
pub const ANIMATOR_CLASS: &str = "Animator";

/// Name of the engine class of the 3D nodes that show a model file.
pub const MODEL_CLASS: &str = "Model";

/// Name of the engine class of the nodes that play a sound file.
pub const SOUND_PLAYER_CLASS: &str = "SoundPlayer";

/// Name of the engine class of the bones of cut-out 2D characters.
pub const BONE_2D_CLASS: &str = "Bone2D";

/// Name of the engine class that loads `.scene` files.
pub const SCENE_CLASS: &str = "Scene";

/// Name of the engine class of colors: of sprites and of the background.
pub const COLOR_CLASS: &str = "Color";

/// Name of the engine class of vectors of two `float` components.
pub const VEC2_CLASS: &str = "Vec2";

/// Name of the engine class of vectors of three `float` components.
pub const VEC3_CLASS: &str = "Vec3";

/// The constants of `Vec2` and their components: reading one gives a new
/// vector each time, so changing it changes no other. Up is `+y`.
const VEC2_CONSTANTS: [(&str, &[f32]); 6] = [
    ("ZERO", &[0.0, 0.0]),
    ("ONE", &[1.0, 1.0]),
    ("UP", &[0.0, 1.0]),
    ("DOWN", &[0.0, -1.0]),
    ("LEFT", &[-1.0, 0.0]),
    ("RIGHT", &[1.0, 0.0]),
];

/// The constants of `Vec3` and their components, as those of `Vec2`.
/// Forward is `-z`, where a 3D node with no rotation looks.
const VEC3_CONSTANTS: [(&str, &[f32]); 8] = [
    ("ZERO", &[0.0, 0.0, 0.0]),
    ("ONE", &[1.0, 1.0, 1.0]),
    ("UP", &[0.0, 1.0, 0.0]),
    ("DOWN", &[0.0, -1.0, 0.0]),
    ("LEFT", &[-1.0, 0.0, 0.0]),
    ("RIGHT", &[1.0, 0.0, 0.0]),
    ("FORWARD", &[0.0, 0.0, -1.0]),
    ("BACK", &[0.0, 0.0, 1.0]),
];

/// The components of the constant `name` of the engine class `class`
/// (`Vec2.UP`), if it is one of a vector class.
#[must_use]
pub fn vector_constant(class: &str, name: &str) -> Option<&'static [f32]> {
    let constants: &[(&str, &[f32])] = match class {
        VEC2_CLASS => &VEC2_CONSTANTS,
        VEC3_CLASS => &VEC3_CONSTANTS,
        _ => return None,
    };
    constants
        .iter()
        .find(|(constant, _)| *constant == name)
        .map(|(_, components)| *components)
}

/// The fields of engine classes that are vectors made of other `float`
/// fields of the object (decision 93): reading one gives a new vector with
/// their values, and assigning one copies its components into them.
const VECTOR_PROPERTIES: [(&str, &str, &[&str]); 8] = [
    (NODE_CLASS, "position", &["x", "y"]),
    (NODE_CLASS, "scale", &["scale_x", "scale_y"]),
    (NODE_3D_CLASS, "position_3d", &["x", "y", "z"]),
    (
        NODE_3D_CLASS,
        "scale_3d",
        &["scale_x", "scale_y", "scale_z"],
    ),
    (BODY_CLASS, "velocity", &["velocity_x", "velocity_y"]),
    (
        BODY_CLASS,
        "velocity_3d",
        &["velocity_x", "velocity_y", "velocity_z"],
    ),
    (MESH_CLASS, "tiling", &["tiling_x", "tiling_y"]),
    (MESH_CLASS, "offset", &["offset_x", "offset_y"]),
];

/// The `float` fields that the field `field` of the engine class `class`
/// is a vector of (`position` of `Node`: `x` and `y`), if it is one.
#[must_use]
pub fn vector_property(class: &str, field: &str) -> Option<&'static [&'static str]> {
    VECTOR_PROPERTIES
        .iter()
        .find(|(owner, name, _)| *owner == class && *name == field)
        .map(|(_, _, components)| *components)
}

/// The method every class has that `==` runs (decision 92).
pub const EQUALS_METHOD: &str = "equals";

/// The parameter of `equals`: the object compared with.
const EQUALS_PARAMETER: &str = "other";

/// The engine classes that have objects and no base: each gives `equals`
/// to its objects and those of its subclasses.
const ENGINE_ROOT_CLASSES: [&str; 8] = [
    GAME_CLASS,
    COLOR_CLASS,
    BODY_CLASS,
    NODE_CLASS,
    SOUND_CLASS,
    TWEEN_OPTIONS_CLASS,
    VEC2_CLASS,
    VEC3_CLASS,
];

/// The engine classes without a base whose objects can be copied (games
/// cannot).
const COPIED_ENGINE_CLASSES: [&str; 7] = [
    NODE_CLASS,
    COLOR_CLASS,
    BODY_CLASS,
    SOUND_CLASS,
    TWEEN_OPTIONS_CLASS,
    VEC2_CLASS,
    VEC3_CLASS,
];

/// The method of vectors that makes an independent one.
pub const COPY_METHOD: &str = "copy";

/// The method of vectors that writes their components.
pub const TO_STRING_METHOD: &str = "to_string";

/// Name of the engine class of the sounds a game loads and plays.
pub const SOUND_CLASS: &str = "Sound";

/// Name of the engine class of the game's audio as a whole.
pub const AUDIO_CLASS: &str = "Audio";

/// Name of the engine class of what coroutines wait for.
pub const TIME_CLASS: &str = "Time";

/// Name of the engine class of the physics bodies of nodes.
pub const BODY_CLASS: &str = "Body";

/// Name of the engine class of what a tween does besides going to its
/// value once.
pub const TWEEN_OPTIONS_CLASS: &str = "TweenOptions";

/// The static methods of `Body` that make one, with the sizes of their
/// shape after the kind: of 2D, of 3D, and the capsule of both. A mesh
/// takes the triangles of its node and no sizes.
pub(super) const BODY_SHAPES: [(&str, &[&str]); 6] = [
    ("circle", &["radius"]),
    ("rectangle", &["width", "height"]),
    ("capsule", &["height", "radius"]),
    ("sphere", &["radius"]),
    ("box", &["width", "height", "depth"]),
    ("mesh", &[]),
];

/// The methods of `Body` that list the nodes it touches.
pub(super) const BODY_CONTACT_METHODS: [&str; 3] = ["touching", "just_touched", "just_separated"];

/// The methods of `Body` that tell whether it touches a kind of surface.
pub(super) const BODY_SURFACE_METHODS: [&str; 3] = ["on_floor", "on_wall", "on_ceiling"];

/// The methods of `Input` that take the name of an action.
pub(super) const INPUT_ACTION_METHODS: [(&str, Type); 4] = [
    ("is_down", Type::Bool),
    ("just_pressed", Type::Bool),
    ("just_released", Type::Bool),
    ("strength", Type::Float),
];

/// The method of `Input` that takes two opposite actions.
pub(super) const INPUT_AXIS_METHOD: &str = "axis";

/// The method of `Input` that joins four actions into a `Vec2`.
const INPUT_VECTOR_METHOD: &str = "vector";

/// The methods of `Input` that say where the player points, without arguments.
pub(super) const INPUT_POINTER_METHODS: [(&str, Type); 3] = [
    ("pointer_x", Type::Float),
    ("pointer_y", Type::Float),
    ("has_pointer", Type::Bool),
];

/// The methods of `Input` about the mouse itself: how far it moved, as a
/// `Vec2`, and whether the game keeps its cursor.
const INPUT_MOTION_METHOD: &str = "mouse_motion";
const INPUT_CAPTURE_METHOD: &str = "capture_mouse";
const INPUT_CAPTURED_METHOD: &str = "is_mouse_captured";

/// The class whose `print` writes to the output.
pub const DEBUG_CLASS: &str = "Debug";
/// `Debug.print`, which takes a `string` or a number.
pub const PRINT_METHOD: &str = "print";
/// `Debug.show_fps`, which shows or hides the frames per second.
pub const SHOW_FPS_METHOD: &str = "show_fps";

/// Whether `method` of the class `class` is `Debug.print`.
#[must_use]
pub fn is_debug_print(class: &str, method: &str) -> bool {
    class == DEBUG_CLASS && method == PRINT_METHOD
}

/// Whether `Debug.print` takes a value of type `ty`: a `string`, or a
/// number, which it writes as its `to_string` does.
#[must_use]
pub const fn is_printable(ty: &Type) -> bool {
    matches!(ty, Type::String | Type::Error) || ty.is_numeric()
}

/// Adds the classes implemented by the engine.
pub(super) fn add_native_classes(classes: &mut ClassTable) {
    let mut debug = ClassInfo::new(DEBUG_CLASS.to_owned(), ClassOrigin::Native);
    // Its parameter is a `string`, but numbers are taken too (see
    // `is_printable`), checked apart from the usual arguments.
    debug.methods.push(native_method(
        PRINT_METHOD,
        &[("message", Type::String)],
        Type::Void,
        true,
    ));
    debug.methods.push(native_method(
        SHOW_FPS_METHOD,
        &[("shown", Type::Bool)],
        Type::Void,
        true,
    ));
    classes.add(debug);

    add_input_class(classes);

    let color = add_color_class(classes);
    let body = add_body_class(classes);
    let node = add_node_class(classes, body);
    let tween_options = add_tween_options_class(classes);
    add_tween_methods(classes, node, color, tween_options);
    add_body_methods(classes, body, node);
    add_sprite_class(classes, node, color);
    let camera = add_camera_class(classes, node);
    add_light_2d_class(classes, node, color);
    let node_3d = add_node_3d_class(classes, node);
    add_mesh_class(classes, node_3d, color);
    add_model_class(classes, node_3d);
    add_sound_player_class(classes, node);
    add_light_class(classes, node_3d, color);
    let camera_3d = add_camera_3d_class(classes, node_3d);
    add_animator_class(classes, node);
    add_bone_2d_class(classes, node);

    add_scene_class(classes, node, camera, camera_3d);

    add_sound_class(classes);
    add_audio_class(classes);
    add_vector_classes(classes);
    add_vector_properties(classes);
    add_global_position_methods(classes);
    add_input_vector_methods(classes);

    // What coroutines wait for (seconds of the game, or the next frame),
    // and the game's clock.
    let mut time = ClassInfo::new(TIME_CLASS.to_owned(), ClassOrigin::Native);
    time.methods = vec![
        native_async_method("wait", &[("seconds", Type::Float)]),
        native_async_method("next_frame", &[]),
        native_method("now", &[], Type::Float, true),
        native_method("delta", &[], Type::Float, true),
    ];
    classes.add(time);

    // A game: the engine calls `start` once and `update` every frame, until
    // `quit` is called or the window is closed. Its nodes hang from it.
    let mut game = ClassInfo::new(GAME_CLASS.to_owned(), ClassOrigin::Native);
    game.fields = vec![
        native_field("background", Type::Class(color)),
        native_field("camera", Type::Class(camera).nullable()),
        native_field("camera_3d", Type::Class(camera_3d).nullable()),
        native_field("ambient", Type::Class(color)),
        native_field("ambient_2d", Type::Class(color)),
    ];
    game.methods
        .push(native_method("start", &[], Type::Void, false));
    game.methods.push(native_method(
        "update",
        &[("delta", Type::Float)],
        Type::Void,
        false,
    ));
    game.methods
        .push(native_method("quit", &[], Type::Void, false));
    game.methods.push(native_method(
        "add_child",
        &[("node", Type::Class(node))],
        Type::Void,
        false,
    ));
    classes.add(game);
    add_object_methods_to_engine_roots(classes);
}

/// `equals` and `to_string()` of the engine classes that have objects and
/// no base, which their subclasses inherit (decision 92).
fn add_object_methods_to_engine_roots(classes: &mut ClassTable) {
    for name in ENGINE_ROOT_CLASSES {
        let Some(id) = classes.find(name) else {
            continue;
        };
        let methods = &mut classes.class_mut(id).methods;
        methods.push(equals_method(id));
        if !methods.iter().any(|method| method.name == TO_STRING_METHOD) {
            methods.push(to_string_method());
        }
        if COPIED_ENGINE_CLASSES.contains(&name)
            && !methods.iter().any(|method| method.name == COPY_METHOD)
        {
            methods.push(copy_method(id));
        }
    }
}

/// `func copy() -> Root` of the root class `root`: a copy of the object,
/// of its own class (decision 92).
#[must_use]
pub(super) fn copy_method(root: ClassId) -> MethodInfo {
    native_method(COPY_METHOD, &[], Type::Class(root), false)
}

/// `func to_string() -> string`: how every object is written.
#[must_use]
pub(super) fn to_string_method() -> MethodInfo {
    native_method(TO_STRING_METHOD, &[], Type::String, false)
}

/// `func equals(other: Root) -> bool` of the root class `root`: what `==`
/// runs for its objects and those of its subclasses (decision 92).
#[must_use]
pub(super) fn equals_method(root: ClassId) -> MethodInfo {
    native_method(
        EQUALS_METHOD,
        &[(EQUALS_PARAMETER, Type::Class(root))],
        Type::Bool,
        false,
    )
}

/// `Color`: red, green, blue and opacity, from `0.0` to `1.0`, as image
/// editors show them (sRGB).
fn add_color_class(classes: &mut ClassTable) -> ClassId {
    let mut color = ClassInfo::new(COLOR_CLASS.to_owned(), ClassOrigin::Native);
    let channels = [
        ("r", Type::Float),
        ("g", Type::Float),
        ("b", Type::Float),
        ("a", Type::Float),
    ];
    color.fields = channels
        .iter()
        .map(|(name, ty)| native_field(name, ty.clone()))
        .collect();
    color.constructor = Some(native_constructor(&channels));
    classes.add(color)
}

/// The fields of [`VECTOR_PROPERTIES`], of `Vec2` or `Vec3` after their
/// number of components.
fn add_vector_properties(classes: &mut ClassTable) {
    for (class, name, components) in VECTOR_PROPERTIES {
        let vector = if components.len() == 2 {
            VEC2_CLASS
        } else {
            VEC3_CLASS
        };
        let (Some(class), Some(vector)) = (classes.find(class), classes.find(vector)) else {
            continue;
        };
        let field = native_field(name, Type::Class(vector));
        classes.class_mut(class).fields.push(field);
    }
}

/// The methods of nodes that give where they are in the world as a vector:
/// `global_position()` of `Node` and `global_position_3d()` of `Node3D`.
fn add_global_position_methods(classes: &mut ClassTable) {
    let methods = [
        (NODE_CLASS, "global_position", VEC2_CLASS),
        (NODE_3D_CLASS, "global_position_3d", VEC3_CLASS),
    ];
    for (class, name, vector) in methods {
        let (Some(class), Some(vector)) = (classes.find(class), classes.find(vector)) else {
            continue;
        };
        let method = native_method(name, &[], Type::Class(vector), false);
        classes.class_mut(class).methods.push(method);
    }
}

/// `Input`: the game's input actions, declared in the project settings, where
/// the player points and whether the mouse is captured.
fn add_input_class(classes: &mut ClassTable) {
    let mut input = ClassInfo::new(INPUT_CLASS.to_owned(), ClassOrigin::Native);
    for (name, return_type) in INPUT_ACTION_METHODS {
        input.methods.push(native_method(
            name,
            &[("action", Type::String)],
            return_type,
            true,
        ));
    }
    input.methods.push(native_method(
        INPUT_AXIS_METHOD,
        &[("negative", Type::String), ("positive", Type::String)],
        Type::Float,
        true,
    ));
    for (name, return_type) in INPUT_POINTER_METHODS {
        input
            .methods
            .push(native_method(name, &[], return_type, true));
    }
    input.methods.push(native_method(
        INPUT_CAPTURE_METHOD,
        &[("captured", Type::Bool)],
        Type::Void,
        true,
    ));
    input
        .methods
        .push(native_method(INPUT_CAPTURED_METHOD, &[], Type::Bool, true));
    classes.add(input);
}

/// `Input.vector(left, right, up, down) -> Vec2`: the movement four
/// actions ask for, never longer than 1. `Input.mouse_motion() -> Vec2`.
fn add_input_vector_methods(classes: &mut ClassTable) {
    let (Some(input), Some(vector)) = (classes.find(INPUT_CLASS), classes.find(VEC2_CLASS)) else {
        return;
    };
    let actions = ["left", "right", "up", "down"].map(|action| (action, Type::String));
    let method = native_method(INPUT_VECTOR_METHOD, &actions, Type::Class(vector), true);
    let motion = native_method(INPUT_MOTION_METHOD, &[], Type::Class(vector), true);
    classes.class_mut(input).methods.extend([method, motion]);
}

/// `Vec2` and `Vec3`, with the methods only one of them has.
fn add_vector_classes(classes: &mut ClassTable) {
    let vec2 = add_vector_class(classes, VEC2_CLASS, &["x", "y"], &VEC2_CONSTANTS);
    classes.class_mut(vec2).methods.extend([
        native_method("angle", &[], Type::Float, false),
        native_method(
            "rotated",
            &[("angle", Type::Float)],
            Type::Class(vec2),
            false,
        ),
    ]);
    let vec3 = add_vector_class(classes, VEC3_CLASS, &["x", "y", "z"], &VEC3_CONSTANTS);
    classes.class_mut(vec3).methods.push(native_method(
        "cross",
        &[("other", Type::Class(vec3))],
        Type::Class(vec3),
        false,
    ));
}

/// `Vec2` or `Vec3`: `float` components called `components`, and its
/// `constants`. They are objects, shared like the others; `copy()` makes
/// an independent one (decision 91). Its methods common to both kinds.
fn add_vector_class(
    classes: &mut ClassTable,
    name: &str,
    components: &[&str],
    constants: &[(&str, &[f32])],
) -> ClassId {
    let mut vector = ClassInfo::new(name.to_owned(), ClassOrigin::Native);
    let parameters: Vec<(&str, Type)> = components
        .iter()
        .map(|component| (*component, Type::Float))
        .collect();
    vector.fields = components
        .iter()
        .map(|component| native_field(component, Type::Float))
        .collect();
    vector.constructor = Some(native_constructor(&parameters));
    let id = classes.add(vector);
    let vector = Type::Class(id);
    let methods = [
        native_method(COPY_METHOD, &[], vector.clone(), false),
        native_method(TO_STRING_METHOD, &[], Type::String, false),
        native_method("length", &[], Type::Float, false),
        native_method("length_squared", &[], Type::Float, false),
        native_method("normalized", &[], vector.clone(), false),
        native_method("dot", &[("other", vector.clone())], Type::Float, false),
        native_method(
            "distance_to",
            &[("other", vector.clone())],
            Type::Float,
            false,
        ),
        native_method(
            "lerp",
            &[("to", vector.clone()), ("weight", Type::Float)],
            vector.clone(),
            false,
        ),
    ];
    let class = classes.class_mut(id);
    class.methods.extend(methods);
    class.constants = constants
        .iter()
        .map(|(constant, _)| native_constant(constant, vector.clone()))
        .collect();
    id
}

/// `Node`: an object of the scene tree, placed relative to its parent. The
/// engine calls `start` once and `update` every frame while it is in the tree.
fn add_node_class(classes: &mut ClassTable, body: ClassId) -> ClassId {
    let mut node = ClassInfo::new(NODE_CLASS.to_owned(), ClassOrigin::Native);
    node.fields = vec![
        native_field("name", Type::String),
        native_field("x", Type::Float),
        native_field("y", Type::Float),
        native_field("rotation", Type::Float),
        native_field("scale_x", Type::Float),
        native_field("scale_y", Type::Float),
        native_field("visible", Type::Bool),
        native_field("body", Type::Class(body).nullable()),
        native_field("tags", Type::list(Type::String)),
    ];
    node.constructor = Some(native_constructor(&[("name", Type::String)]));
    let id = classes.add(node);
    let node_type = Type::Class(id);
    let methods = [
        native_method("start", &[], Type::Void, false),
        native_method("update", &[("delta", Type::Float)], Type::Void, false),
        native_method(
            "add_child",
            &[("child", node_type.clone())],
            Type::Void,
            false,
        ),
        native_method("remove", &[], Type::Void, false),
        native_method("parent", &[], node_type.clone().nullable(), false),
        native_method("children", &[], Type::list(node_type.clone()), false),
        native_method(
            "find_child",
            &[("name", Type::String)],
            node_type.clone().nullable(),
            false,
        ),
        native_method("has_tag", &[("tag", Type::String)], Type::Bool, false),
        native_method(
            "find_by_name",
            &[("name", Type::String)],
            node_type.clone().nullable(),
            false,
        ),
        native_method(
            "find_by_tag",
            &[("tag", Type::String)],
            Type::list(node_type),
            false,
        ),
        native_method("global_x", &[], Type::Float, false),
        native_method("global_y", &[], Type::Float, false),
        native_method("global_rotation", &[], Type::Float, false),
        native_method(
            "set_global_position",
            &[("x", Type::Float), ("y", Type::Float)],
            Type::Void,
            false,
        ),
        native_method(
            "set_global_rotation",
            &[("angle", Type::Float)],
            Type::Void,
            false,
        ),
        native_method(
            "translate",
            &[("x", Type::Float), ("y", Type::Float)],
            Type::Void,
            false,
        ),
        native_method(
            "translate_global",
            &[("x", Type::Float), ("y", Type::Float)],
            Type::Void,
            false,
        ),
        native_method("rotate", &[("angle", Type::Float)], Type::Void, false),
    ];
    classes.class_mut(id).methods = methods.into();
    id
}

/// `TweenOptions`: what a tween started with `tween_with` does besides
/// going to its value once: wait `delay` seconds first, come `back`, and
/// play `repeats` times (`-1`: forever).
fn add_tween_options_class(classes: &mut ClassTable) -> ClassId {
    let mut options = ClassInfo::new(TWEEN_OPTIONS_CLASS.to_owned(), ClassOrigin::Native);
    options.fields = vec![
        native_field("delay", Type::Float),
        native_field("back", Type::Bool),
        native_field("repeats", Type::Int),
    ];
    options.constructor = Some(native_constructor(&[]));
    classes.add(options)
}

/// The tweens of `Node` (decision 80): `async` methods that take one of
/// its properties, by name, to a value over some seconds with an ease, and
/// `stop_tweens`.
fn add_tween_methods(classes: &mut ClassTable, node: ClassId, color: ClassId, options: ClassId) {
    let tween = |name: &str, goal: (&str, Type), extra: Option<(&str, Type)>| {
        let mut parameters = vec![
            ("property", Type::String),
            goal,
            ("seconds", Type::Float),
            ("ease", Type::String),
        ];
        parameters.extend(extra);
        MethodInfo {
            execution: Execution::Async,
            ..native_method(name, &parameters, Type::Void, false)
        }
    };
    let methods = [
        tween("tween", ("to", Type::Float), None),
        tween("tween_by", ("by", Type::Float), None),
        tween("tween_color", ("to", Type::Class(color)), None),
        tween(
            "tween_with",
            ("to", Type::Float),
            Some(("options", Type::Class(options))),
        ),
        native_method("stop_tweens", &[], Type::Void, false),
    ];
    classes.class_mut(node).methods.extend(methods);
}

/// `Body`: the physics body of a node, made with `Body.circle`,
/// `Body.rectangle` or `Body.capsule` for 2D nodes, and `Body.sphere`,
/// `Body.box` or `Body.capsule` for 3D nodes (there is no `init`). Its kind
/// and shape are words, and it keeps the sizes of every shape.
fn add_body_class(classes: &mut ClassTable) -> ClassId {
    let mut body = ClassInfo::new(BODY_CLASS.to_owned(), ClassOrigin::Native);
    let floats = [
        "radius",
        "width",
        "height",
        "depth",
        "offset_x",
        "offset_y",
        "offset_z",
        "gravity_scale",
        "friction",
        "bounciness",
        "density",
        "max_slope",
        "step_height",
        "velocity_x",
        "velocity_y",
        "velocity_z",
    ];
    body.fields = [("kind", Type::String), ("shape", Type::String)]
        .into_iter()
        .chain(floats.into_iter().map(|name| (name, Type::Float)))
        .chain([("fixed_rotation", Type::Bool), ("sensor", Type::Bool)])
        .map(|(name, ty)| native_field(name, ty))
        .collect();
    body.constructor = Some(ConstructorInfo {
        parameters: Vec::new(),
        is_private: true,
        span: Span::new(0, 0),
    });
    classes.add(body)
}

/// The methods of `Body`, which name `Node`s.
fn add_body_methods(classes: &mut ClassTable, body: ClassId, node: ClassId) {
    let mut methods: Vec<MethodInfo> = BODY_SHAPES
        .iter()
        .map(|(name, sizes)| {
            let parameters: Vec<(&str, Type)> = [("kind", Type::String)]
                .into_iter()
                .chain(sizes.iter().map(|size| (*size, Type::Float)))
                .collect();
            native_method(name, &parameters, Type::Class(body), true)
        })
        .collect();
    methods.push(native_method(
        "apply_impulse",
        &[("x", Type::Float), ("y", Type::Float)],
        Type::Void,
        false,
    ));
    methods.push(native_method(
        "apply_impulse_3d",
        &[("x", Type::Float), ("y", Type::Float), ("z", Type::Float)],
        Type::Void,
        false,
    ));
    methods.extend(
        BODY_CONTACT_METHODS
            .iter()
            .map(|name| native_method(name, &[], Type::list(Type::Class(node)), false)),
    );
    methods.extend(
        BODY_SURFACE_METHODS
            .iter()
            .map(|name| native_method(name, &[], Type::Bool, false)),
    );
    classes.class_mut(body).methods = methods;
}

/// `Sprite`: a node that shows an image of the asset folder.
fn add_sprite_class(classes: &mut ClassTable, node: ClassId, color: ClassId) -> ClassId {
    let mut sprite = ClassInfo::new(SPRITE_CLASS.to_owned(), ClassOrigin::Native);
    sprite.base = Some(node);
    sprite.fields = vec![
        native_field("texture", Type::String),
        native_field("width", Type::Float),
        native_field("height", Type::Float),
        native_field("layer", Type::Int),
        native_field("pixelated", Type::Bool),
        native_field("color", Type::Class(color)),
        native_field("columns", Type::Int),
        native_field("rows", Type::Int),
        native_field("frame", Type::Int),
        native_field("frames", Type::String),
        native_field("region_x", Type::Int),
        native_field("region_y", Type::Int),
        native_field("region_width", Type::Int),
        native_field("region_height", Type::Int),
        native_field("slice", Type::String),
        native_field("anchor_x", Type::Float),
        native_field("anchor_y", Type::Float),
    ];
    sprite.constructor = Some(native_constructor(&[
        ("name", Type::String),
        ("texture", Type::String),
    ]));
    sprite.methods = playing_methods();
    classes.add(sprite)
}

/// `Camera2D`: a node the game is seen from, when it is the game's `camera`;
/// a `main` one becomes it when it enters the game's tree. It can follow a
/// node and keep its view within limits.
fn add_camera_class(classes: &mut ClassTable, node: ClassId) -> ClassId {
    let mut camera = ClassInfo::new(CAMERA_CLASS.to_owned(), ClassOrigin::Native);
    camera.base = Some(node);
    camera.fields = vec![
        native_field("view_height", Type::Float),
        native_field("main", Type::Bool),
        native_field("follow", Type::String),
        native_field("smoothing", Type::Float),
        native_field("follow_x", Type::Float),
        native_field("follow_y", Type::Float),
        native_field("dead_zone_width", Type::Float),
        native_field("dead_zone_height", Type::Float),
        native_field("limit_left", Type::Float.nullable()),
        native_field("limit_right", Type::Float.nullable()),
        native_field("limit_bottom", Type::Float.nullable()),
        native_field("limit_top", Type::Float.nullable()),
    ];
    camera.methods.push(shake_method());
    camera.constructor = Some(native_constructor(&[("name", Type::String)]));
    classes.add(camera)
}

/// `shake` of `Camera2D` and `Camera3D`: moves what is seen for a while,
/// never the camera's node.
fn shake_method() -> MethodInfo {
    native_method(
        "shake",
        &[("strength", Type::Float), ("seconds", Type::Float)],
        Type::Void,
        false,
    )
}

/// `Bone2D`: a joint of a cut-out 2D character, whose sprites hang from it
/// and turn with it (decision 82). It is not drawn while the game plays.
fn add_bone_2d_class(classes: &mut ClassTable, node: ClassId) -> ClassId {
    let mut bone = ClassInfo::new(BONE_2D_CLASS.to_owned(), ClassOrigin::Native);
    bone.base = Some(node);
    bone.fields = vec![native_field("length", Type::Float)];
    bone.constructor = Some(native_constructor(&[("name", Type::String)]));
    classes.add(bone)
}

/// `Scene`: builds the nodes of a `.scene` file, or gives `null` if it
/// cannot, and finds the nodes of the game's tree and its cameras.
fn add_scene_class(
    classes: &mut ClassTable,
    node: ClassId,
    camera: ClassId,
    camera_3d: ClassId,
) -> ClassId {
    let mut scene = ClassInfo::new(SCENE_CLASS.to_owned(), ClassOrigin::Native);
    scene.methods.push(native_method(
        "load",
        &[("path", Type::String)],
        Type::Class(node).nullable(),
        true,
    ));
    // Find the nodes of the game's tree, from any script.
    scene.methods.push(native_method(
        "find_by_name",
        &[("name", Type::String)],
        Type::Class(node).nullable(),
        true,
    ));
    scene.methods.push(native_method(
        "find_by_tag",
        &[("tag", Type::String)],
        Type::list(Type::Class(node)),
        true,
    ));
    // The cameras the game is seen from, from any script.
    scene.methods.push(native_method(
        "camera",
        &[],
        Type::Class(camera).nullable(),
        true,
    ));
    scene.methods.push(native_method(
        "camera_3d",
        &[],
        Type::Class(camera_3d).nullable(),
        true,
    ));
    classes.add(scene)
}

/// `Animator`: a node that plays the animations of an `.anim` file on its
/// parent and the nodes under it.
fn add_animator_class(classes: &mut ClassTable, node: ClassId) -> ClassId {
    let mut animator = ClassInfo::new(ANIMATOR_CLASS.to_owned(), ClassOrigin::Native);
    animator.base = Some(node);
    animator.fields = vec![
        native_field("animations", Type::String),
        native_field("states", Type::String),
    ];
    animator.constructor = Some(native_constructor(&[("name", Type::String)]));
    animator.methods = playing_methods();
    animator.methods.extend(machine_methods());
    classes.add(animator)
}

/// The methods of the nodes that play animations: `Sprite` and `Animator`.
fn playing_methods() -> Vec<MethodInfo> {
    vec![
        native_method("play", &[("name", Type::String)], Type::Void, false),
        native_method("stop", &[], Type::Void, false),
        native_method("is_playing", &[], Type::Bool, false),
        native_method("animation", &[], Type::String, false),
        native_method(
            "animation_finished",
            &[("name", Type::String)],
            Type::Void,
            false,
        ),
    ]
}

/// The methods of an `Animator`'s state machine (decision 81).
fn machine_methods() -> [MethodInfo; 4] {
    [
        native_method(
            "set_value",
            &[("name", Type::String), ("value", Type::Float)],
            Type::Void,
            false,
        ),
        native_method(
            "set_flag",
            &[("name", Type::String), ("value", Type::Bool)],
            Type::Void,
            false,
        ),
        native_method("trigger", &[("name", Type::String)], Type::Void, false),
        native_method("state", &[], Type::String, false),
    ]
}

/// `Node3D`: a node placed in 3D. Its `x`, `y`, `rotation` (the roll,
/// around z) and scales are those of `Node`; it adds the depth and the
/// other two angles.
fn add_node_3d_class(classes: &mut ClassTable, node: ClassId) -> ClassId {
    let mut node_3d = ClassInfo::new(NODE_3D_CLASS.to_owned(), ClassOrigin::Native);
    node_3d.base = Some(node);
    node_3d.fields = ["z", "pitch", "yaw", "scale_z"]
        .into_iter()
        .map(|name| native_field(name, Type::Float))
        .collect();
    node_3d.constructor = Some(native_constructor(&[("name", Type::String)]));
    let point = [("x", Type::Float), ("y", Type::Float), ("z", Type::Float)];
    node_3d.methods = vec![
        native_method("look_at", &point, Type::Void, false),
        native_method("global_z", &[], Type::Float, false),
        native_method("set_global_position_3d", &point, Type::Void, false),
        native_method("translate_3d", &point, Type::Void, false),
        native_method("translate_global_3d", &point, Type::Void, false),
    ];
    classes.add(node_3d)
}

/// `SoundPlayer`: a node that plays a sound file (decision 87), as
/// Unity's audio sources do.
fn add_sound_player_class(classes: &mut ClassTable, node: ClassId) -> ClassId {
    let mut player = ClassInfo::new(SOUND_PLAYER_CLASS.to_owned(), ClassOrigin::Native);
    player.base = Some(node);
    player.fields = vec![
        native_field("sound", Type::String),
        native_field("volume", Type::Float),
        native_field("looping", Type::Bool),
        native_field("play_on_start", Type::Bool),
        native_field("group", Type::String),
        native_field("spatial", Type::Bool),
        native_field("near", Type::Float),
        native_field("far", Type::Float),
    ];
    player.constructor = Some(native_constructor(&[
        ("name", Type::String),
        ("sound", Type::String),
    ]));
    player.methods = vec![
        native_method("play", &[], Type::Void, false),
        native_method("stop", &[], Type::Void, false),
        native_method("is_playing", &[], Type::Bool, false),
    ];
    classes.add(player)
}

/// `Mesh`: a 3D node that shows a basic shape with a PBR surface.
/// `Model`: a 3D node that shows a glTF model file whole, every mesh and
/// material of it (decision 83).
fn add_model_class(classes: &mut ClassTable, node_3d: ClassId) -> ClassId {
    let mut model = ClassInfo::new(MODEL_CLASS.to_owned(), ClassOrigin::Native);
    model.base = Some(node_3d);
    model.fields = vec![native_field("file", Type::String)];
    model.constructor = Some(native_constructor(&[
        ("name", Type::String),
        ("file", Type::String),
    ]));
    classes.add(model)
}

fn add_mesh_class(classes: &mut ClassTable, node_3d: ClassId, color: ClassId) -> ClassId {
    let mut mesh = ClassInfo::new(MESH_CLASS.to_owned(), ClassOrigin::Native);
    mesh.base = Some(node_3d);
    let floats = ["width", "height", "depth", "radius"]
        .into_iter()
        .map(|name| (name, Type::Float));
    mesh.fields = [("shape", Type::String)]
        .into_iter()
        .chain(floats)
        .chain([
            ("color", Type::Class(color)),
            ("metallic", Type::Float),
            ("roughness", Type::Float),
            ("texture", Type::String),
            ("pixelated", Type::Bool),
            ("tiling_x", Type::Float),
            ("tiling_y", Type::Float),
            ("offset_x", Type::Float),
            ("offset_y", Type::Float),
        ])
        .map(|(name, ty)| native_field(name, ty))
        .collect();
    mesh.constructor = Some(native_constructor(&[
        ("name", Type::String),
        ("shape", Type::String),
    ]));
    classes.add(mesh)
}

/// `Light`: a 3D node that lights the meshes.
fn add_light_class(classes: &mut ClassTable, node_3d: ClassId, color: ClassId) -> ClassId {
    let mut light = ClassInfo::new(LIGHT_CLASS.to_owned(), ClassOrigin::Native);
    light.base = Some(node_3d);
    light.fields = vec![
        native_field("kind", Type::String),
        native_field("color", Type::Class(color)),
        native_field("intensity", Type::Float),
        native_field("range", Type::Float),
        native_field("angle", Type::Float),
        native_field("blend", Type::Float),
        native_field("shadows", Type::Bool.nullable()),
        native_field("shadow_resolution", Type::Int.nullable()),
    ];
    light.constructor = Some(native_constructor(&[
        ("name", Type::String),
        ("kind", Type::String),
    ]));
    classes.add(light)
}

/// `Light2D`: a 2D node that lights the sprites: a point light or a spot,
/// with the same fields as `Light`.
fn add_light_2d_class(classes: &mut ClassTable, node: ClassId, color: ClassId) -> ClassId {
    let mut light = ClassInfo::new(LIGHT_2D_CLASS.to_owned(), ClassOrigin::Native);
    light.base = Some(node);
    light.fields = vec![
        native_field("kind", Type::String),
        native_field("color", Type::Class(color)),
        native_field("intensity", Type::Float),
        native_field("range", Type::Float),
        native_field("angle", Type::Float),
        native_field("blend", Type::Float),
    ];
    light.constructor = Some(native_constructor(&[
        ("name", Type::String),
        ("kind", Type::String),
    ]));
    classes.add(light)
}

/// `Camera3D`: a 3D node the game is seen from, when it is the game's
/// `camera_3d`, in perspective or in a parallel `projection`; a `main` one
/// becomes it when it enters the game's tree. It can follow a node, turning
/// around it with the project's actions
/// and the captured mouse.
fn add_camera_3d_class(classes: &mut ClassTable, node_3d: ClassId) -> ClassId {
    let mut camera = ClassInfo::new(CAMERA_3D_CLASS.to_owned(), ClassOrigin::Native);
    camera.base = Some(node_3d);
    camera.fields = vec![
        native_field("projection", Type::String),
        native_field("fov", Type::Float),
        native_field("size", Type::Float),
        native_field("oblique_angle", Type::Float),
        native_field("oblique_depth", Type::Float),
        native_field("main", Type::Bool),
        native_field("follow", Type::String),
        native_field("distance", Type::Float),
        native_field("smoothing", Type::Float),
        native_field("follow_x", Type::Float),
        native_field("follow_y", Type::Float),
        native_field("follow_z", Type::Float),
        native_field("turn_speed", Type::Float),
        native_field("mouse_sensitivity", Type::Float),
        native_field("min_pitch", Type::Float),
        native_field("max_pitch", Type::Float),
        native_field("left_action", Type::String),
        native_field("right_action", Type::String),
        native_field("up_action", Type::String),
        native_field("down_action", Type::String),
    ];
    camera.methods.push(shake_method());
    camera.constructor = Some(native_constructor(&[("name", Type::String)]));
    classes.add(camera)
}

/// `Sound`: a sound file of the asset folder, loaded with `Sound.load`
/// (there is no `init`). Each `play` starts it once more, at its `volume`,
/// looping if `looping`; `stop` stops every playing it started.
/// `Audio`: the volume every sound is scaled by, and those of the groups
/// of sounds (decision 87).
fn add_audio_class(classes: &mut ClassTable) {
    let mut audio = ClassInfo::new(AUDIO_CLASS.to_owned(), ClassOrigin::Native);
    audio.methods = vec![
        native_method("volume", &[], Type::Float, true),
        native_method("set_volume", &[("volume", Type::Float)], Type::Void, true),
        native_method(
            "group_volume",
            &[("group", Type::String)],
            Type::Float,
            true,
        ),
        native_method(
            "set_group_volume",
            &[("group", Type::String), ("volume", Type::Float)],
            Type::Void,
            true,
        ),
    ];
    classes.add(audio);
}

fn add_sound_class(classes: &mut ClassTable) -> ClassId {
    let mut sound = ClassInfo::new(SOUND_CLASS.to_owned(), ClassOrigin::Native);
    sound.fields = vec![
        native_field("volume", Type::Float),
        native_field("looping", Type::Bool),
        native_field("group", Type::String),
    ];
    sound.constructor = Some(ConstructorInfo {
        parameters: Vec::new(),
        is_private: true,
        span: Span::new(0, 0),
    });
    let id = classes.add(sound);
    classes.class_mut(id).methods = vec![
        native_method(
            "load",
            &[("path", Type::String)],
            Type::Class(id).nullable(),
            true,
        ),
        native_method("play", &[], Type::Void, false),
        native_method("stop", &[], Type::Void, false),
        native_method("is_playing", &[], Type::Bool, false),
    ];
    id
}

/// A public field of an engine class; the engine gives it its first value.
fn native_field(name: &str, ty: Type) -> FieldInfo {
    FieldInfo {
        name: name.to_owned(),
        ty,
        is_private: false,
        is_exported: false,
        default: None,
        hints: InspectorHints::default(),
        has_initializer: true,
        span: Span::new(0, 0),
    }
}

/// A public constant of an engine class, of type `ty`.
fn native_constant(name: &str, ty: Type) -> ConstantInfo {
    ConstantInfo {
        name: name.to_owned(),
        ty,
        is_private: false,
        span: Span::new(0, 0),
        resolved: true,
    }
}

/// The public `init` of an engine class.
fn native_constructor(parameters: &[(&str, Type)]) -> ConstructorInfo {
    ConstructorInfo {
        parameters: parameters_of(parameters),
        is_private: false,
        span: Span::new(0, 0),
    }
}

fn parameters_of(parameters: &[(&str, Type)]) -> Vec<ParameterInfo> {
    parameters
        .iter()
        .map(|(name, ty)| ParameterInfo {
            name: (*name).to_owned(),
            ty: ty.clone(),
        })
        .collect()
}

/// A method of an engine class.
fn native_method(
    name: &str,
    parameters: &[(&str, Type)],
    return_type: Type,
    is_static: bool,
) -> MethodInfo {
    MethodInfo {
        name: name.to_owned(),
        parameters: parameters_of(parameters),
        return_type,
        is_static,
        is_private: false,
        is_override: false,
        execution: Execution::Direct,
        span: None,
    }
}

/// A static method of an engine class that coroutines wait for, with
/// `await`; it gives nothing back.
fn native_async_method(name: &str, parameters: &[(&str, Type)]) -> MethodInfo {
    MethodInfo {
        execution: Execution::Async,
        ..native_method(name, parameters, Type::Void, true)
    }
}

/// A method of a basic type or list. The receiver type tells them apart:
/// `abs` of an `int` and of a `float` are both [`BuiltinMethod::Abs`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BuiltinMethod {
    /// `abs()`: value without sign.
    Abs,
    /// `min(other)`: the smaller value.
    Min,
    /// `max(other)`: the larger value.
    Max,
    /// `floor()`: rounds down.
    Floor,
    /// `ceil()`: rounds up.
    Ceil,
    /// `round()`: rounds to the nearest whole number.
    Round,
    /// `sqrt()`: square root.
    Sqrt,
    /// `sin()`: sine of an angle in radians.
    Sin,
    /// `cos()`: cosine of an angle in radians.
    Cos,
    /// `y.atan2(x)`: the angle in radians, from -π to π, of the direction
    /// `(x, y)` from the `+x` axis towards `+y`.
    Atan2,
    /// `to_string()`: the value as text.
    ToString,
    /// `length()`: number of characters or elements.
    Length,
    /// `is_empty()`: whether there are no characters or elements.
    IsEmpty,
    /// `contains(value)`: whether a text or element is present.
    Contains,
    /// `to_upper()`: text in capitals.
    ToUpper,
    /// `to_lower()`: text in lower case.
    ToLower,
    /// `push(value)`: adds an element at the end.
    Push,
    /// `pop()`: removes the last element, `null` if there is none.
    Pop,
    /// `clear()`: removes every element.
    Clear,
}

const BUILTIN_METHODS: [(&str, BuiltinMethod); 19] = [
    ("abs", BuiltinMethod::Abs),
    ("min", BuiltinMethod::Min),
    ("max", BuiltinMethod::Max),
    ("floor", BuiltinMethod::Floor),
    ("ceil", BuiltinMethod::Ceil),
    ("round", BuiltinMethod::Round),
    ("sqrt", BuiltinMethod::Sqrt),
    ("sin", BuiltinMethod::Sin),
    ("cos", BuiltinMethod::Cos),
    ("atan2", BuiltinMethod::Atan2),
    ("to_string", BuiltinMethod::ToString),
    ("length", BuiltinMethod::Length),
    ("is_empty", BuiltinMethod::IsEmpty),
    ("contains", BuiltinMethod::Contains),
    ("to_upper", BuiltinMethod::ToUpper),
    ("to_lower", BuiltinMethod::ToLower),
    ("push", BuiltinMethod::Push),
    ("pop", BuiltinMethod::Pop),
    ("clear", BuiltinMethod::Clear),
];

impl BuiltinMethod {
    /// How the method is called in StarScript.
    #[must_use]
    pub fn name(self) -> &'static str {
        BUILTIN_METHODS
            .iter()
            .find(|(_, method)| *method == self)
            .map_or("", |(name, _)| name)
    }
}

/// Parameter types and return type of a builtin method.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuiltinSignature {
    /// Which method it is.
    pub method: BuiltinMethod,
    /// The types of its parameters, in order.
    pub parameters: Vec<Type>,
    /// What it gives.
    pub return_type: Type,
}

/// Every method a value of type `receiver` has, in a fixed order. Tools
/// use it to suggest them.
pub fn builtin_methods(receiver: &Type) -> impl Iterator<Item = BuiltinSignature> + '_ {
    BUILTIN_METHODS
        .iter()
        .filter_map(|(name, _)| builtin_method(receiver, name))
}

/// The method `name` of a value of type `receiver`, if it has one.
#[must_use]
pub fn builtin_method(receiver: &Type, name: &str) -> Option<BuiltinSignature> {
    let method = BUILTIN_METHODS
        .iter()
        .find(|(method_name, _)| *method_name == name)
        .map(|(_, method)| *method)?;
    let (parameters, return_type) = builtin_signature(receiver, method)?;
    Some(BuiltinSignature {
        method,
        parameters,
        return_type,
    })
}

fn builtin_signature(receiver: &Type, method: BuiltinMethod) -> Option<(Vec<Type>, Type)> {
    use BuiltinMethod as Method;

    let signature = match (receiver, method) {
        (number, Method::Abs) if number.is_numeric() => (vec![], receiver.clone()),
        (number, Method::Min | Method::Max) if number.is_numeric() => {
            (vec![receiver.clone()], receiver.clone())
        }
        (
            Type::Float | Type::Double,
            Method::Floor | Method::Ceil | Method::Round | Method::Sqrt | Method::Sin | Method::Cos,
        ) => (vec![], receiver.clone()),
        (Type::Float | Type::Double, Method::Atan2) => (vec![receiver.clone()], receiver.clone()),
        (value, Method::ToString) if value.is_numeric() => (vec![], Type::String),
        (Type::Bool | Type::String, Method::ToString)
        | (Type::String, Method::ToUpper | Method::ToLower) => (vec![], Type::String),
        (Type::String | Type::List(_), Method::Length) => (vec![], Type::Int),
        (Type::String | Type::List(_), Method::IsEmpty) => (vec![], Type::Bool),
        (Type::String, Method::Contains) => (vec![Type::String], Type::Bool),
        (Type::List(element), Method::Contains) => (vec![(**element).clone()], Type::Bool),
        (Type::List(element), Method::Push) => (vec![(**element).clone()], Type::Void),
        (Type::List(element), Method::Pop) => (vec![], element.clone().nullable()),
        (Type::List(_), Method::Clear) => (vec![], Type::Void),
        _ => return None,
    };
    Some(signature)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_builtin_has_a_name() {
        for (name, method) in BUILTIN_METHODS {
            assert_eq!(method.name(), name);
        }
    }

    #[test]
    fn list_methods_use_the_element_type() {
        let list = Type::list(Type::String);

        let push = builtin_method(&list, "push").expect("lists have push");
        let pop = builtin_method(&list, "pop").expect("lists have pop");

        assert_eq!(push.parameters, [Type::String]);
        assert_eq!(pop.return_type, Type::String.nullable());
    }

    #[test]
    fn every_method_of_a_type_is_listed() {
        let names: Vec<&str> = builtin_methods(&Type::Int)
            .map(|signature| signature.method.name())
            .collect();

        assert_eq!(names, ["abs", "min", "max", "to_string"]);
    }

    #[test]
    fn methods_only_exist_on_their_types() {
        assert!(builtin_method(&Type::Float, "sqrt").is_some());
        assert!(builtin_method(&Type::Int, "sqrt").is_none());
        assert!(builtin_method(&Type::Bool, "length").is_none());
        assert!(builtin_method(&Type::Int, "explode").is_none());
        assert!(builtin_method(&Type::Short, "abs").is_some());
        assert!(builtin_method(&Type::Double, "sqrt").is_some());
        assert!(builtin_method(&Type::Float, "sin").is_some());
        assert!(builtin_method(&Type::Int, "cos").is_none());
        assert_eq!(
            builtin_method(&Type::Double, "atan2").map(|atan2| atan2.parameters),
            Some(vec![Type::Double])
        );
        assert!(builtin_method(&Type::BigInt, "to_string").is_some());
    }
}
