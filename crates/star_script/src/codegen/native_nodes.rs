//! Modules of the engine's node classes written from a description:
//! `Sprite`, `Camera2D`, `Light2D`, `Animator`, `Bone2D` and `Node3D`, which extend
//! `Node`; and
//! `Mesh`, `Light` and `Camera3D`, which extend `Node3D`.
//!
//! They all have the same shape, so they are written from a description of
//! each class: the type of its fields (in `star_script_runtime`), the
//! arguments of its `init`, and its own methods.

use super::writer::Writer;

/// The path of the modules of the engine classes.
const CLASSES: &str = "crate::classes";

/// A method of an engine node class, as Rust: the name, the parameters
/// after the receiver, the arguments that pass them on and the return type
/// (with its arrow, or empty).
#[derive(Clone, Copy)]
struct Method {
    name: &'static str,
    parameters: &'static str,
    arguments: &'static str,
    returns: &'static str,
}

/// The methods of `Node`, which every node class implements.
const NODE_METHODS: [Method; 27] = [
    Method {
        name: "equals",
        parameters: "other: crate::classes::Node::Ref",
        arguments: "other",
        returns: " -> bool",
    },
    Method {
        name: "to_string",
        parameters: "",
        arguments: "",
        returns: " -> ::std::string::String",
    },
    Method {
        name: "copy",
        parameters: "",
        arguments: "",
        returns: " -> crate::classes::Node::Ref",
    },
    Method {
        name: "start",
        parameters: "",
        arguments: "",
        returns: "",
    },
    Method {
        name: "update",
        parameters: "delta: f32",
        arguments: "delta",
        returns: "",
    },
    Method {
        name: "add_child",
        parameters: "child: crate::classes::Node::Ref",
        arguments: "child",
        returns: "",
    },
    Method {
        name: "remove",
        parameters: "",
        arguments: "",
        returns: "",
    },
    Method {
        name: "parent",
        parameters: "",
        arguments: "",
        returns: " -> ::std::option::Option<crate::classes::Node::Ref>",
    },
    Method {
        name: "children",
        parameters: "",
        arguments: "",
        returns: " -> ::star_script_runtime::List<crate::classes::Node::Ref>",
    },
    Method {
        name: "find_child",
        parameters: "name: ::std::string::String",
        arguments: "name",
        returns: " -> ::std::option::Option<crate::classes::Node::Ref>",
    },
    Method {
        name: "has_tag",
        parameters: "tag: ::std::string::String",
        arguments: "tag",
        returns: " -> bool",
    },
    Method {
        name: "find_by_name",
        parameters: "name: ::std::string::String",
        arguments: "name",
        returns: " -> ::std::option::Option<crate::classes::Node::Ref>",
    },
    Method {
        name: "find_by_tag",
        parameters: "tag: ::std::string::String",
        arguments: "tag",
        returns: " -> ::star_script_runtime::List<crate::classes::Node::Ref>",
    },
    Method {
        name: "global_x",
        parameters: "",
        arguments: "",
        returns: " -> f32",
    },
    Method {
        name: "global_y",
        parameters: "",
        arguments: "",
        returns: " -> f32",
    },
    Method {
        name: "global_rotation",
        parameters: "",
        arguments: "",
        returns: " -> f32",
    },
    Method {
        name: "global_position",
        parameters: "",
        arguments: "",
        returns: " -> crate::classes::Vec2::Ref",
    },
    Method {
        name: "set_global_position",
        parameters: "x: f32, y: f32",
        arguments: "x, y",
        returns: "",
    },
    Method {
        name: "set_global_rotation",
        parameters: "angle: f32",
        arguments: "angle",
        returns: "",
    },
    Method {
        name: "translate",
        parameters: "x: f32, y: f32",
        arguments: "x, y",
        returns: "",
    },
    Method {
        name: "translate_global",
        parameters: "x: f32, y: f32",
        arguments: "x, y",
        returns: "",
    },
    Method {
        name: "rotate",
        parameters: "angle: f32",
        arguments: "angle",
        returns: "",
    },
    Method {
        name: "tween",
        parameters: "property: ::std::string::String, to: f32, seconds: f32, ease: ::std::string::String",
        arguments: "property, to, seconds, ease",
        returns: " -> ::star_script_runtime::Task<()>",
    },
    Method {
        name: "tween_by",
        parameters: "property: ::std::string::String, by: f32, seconds: f32, ease: ::std::string::String",
        arguments: "property, by, seconds, ease",
        returns: " -> ::star_script_runtime::Task<()>",
    },
    Method {
        name: "tween_color",
        parameters: "property: ::std::string::String, to: crate::classes::Color::Ref, seconds: f32, ease: ::std::string::String",
        arguments: "property, to, seconds, ease",
        returns: " -> ::star_script_runtime::Task<()>",
    },
    Method {
        name: "tween_with",
        parameters: "property: ::std::string::String, to: f32, seconds: f32, ease: ::std::string::String, options: crate::classes::TweenOptions::Ref",
        arguments: "property, to, seconds, ease, options",
        returns: " -> ::star_script_runtime::Task<()>",
    },
    Method {
        name: "stop_tweens",
        parameters: "",
        arguments: "",
        returns: "",
    },
];

/// The methods `Node3D` adds.
const NODE_3D_METHODS: [Method; 6] = [
    Method {
        name: "look_at",
        parameters: "x: f32, y: f32, z: f32",
        arguments: "x, y, z",
        returns: "",
    },
    Method {
        name: "global_z",
        parameters: "",
        arguments: "",
        returns: " -> f32",
    },
    Method {
        name: "global_position_3d",
        parameters: "",
        arguments: "",
        returns: " -> crate::classes::Vec3::Ref",
    },
    Method {
        name: "set_global_position_3d",
        parameters: "x: f32, y: f32, z: f32",
        arguments: "x, y, z",
        returns: "",
    },
    Method {
        name: "translate_3d",
        parameters: "x: f32, y: f32, z: f32",
        arguments: "x, y, z",
        returns: "",
    },
    Method {
        name: "translate_global_3d",
        parameters: "x: f32, y: f32, z: f32",
        arguments: "x, y, z",
        returns: "",
    },
];

/// `func global_z`: how deep the node is in the world.
const GLOBAL_Z_BODY: &str = "let node_ = crate::AnyObject::Node(::std::rc::Rc::clone(this_));
node_.map_or(0.0, |node_| ::star_script_runtime::nodes::global_position::<crate::classes::Host_>(&node_)[2])";

/// `func global_position_3d`: where the node is in the world.
const GLOBAL_POSITION_3D_BODY: &str = "let node_ = crate::AnyObject::Node(::std::rc::Rc::clone(this_));
let [x, y, z] = node_.map_or([0.0; 3], |node_| ::star_script_runtime::nodes::global_position::<crate::classes::Host_>(&node_));
crate::classes::Vec3::new(x, y, z)";

/// `func set_global_position_3d`: places the node at a point of the world.
const SET_GLOBAL_POSITION_3D_BODY: &str =
    "let node_ = crate::AnyObject::Node(::std::rc::Rc::clone(this_));
if let ::std::option::Option::Some(node_) = node_ {
    ::star_script_runtime::nodes::set_global_position_3d::<crate::classes::Host_>(&node_, [x, y, z]);
}";

/// `func translate_3d`: moves the node in its parent's space.
const TRANSLATE_3D_BODY: &str = "let node_ = crate::AnyObject::Node(::std::rc::Rc::clone(this_));
if let ::std::option::Option::Some(node_) = node_ {
    ::star_script_runtime::nodes::translate_3d::<crate::classes::Host_>(&node_, x, y, z);
}";

/// `func translate_global_3d`: moves the node in the world.
const TRANSLATE_GLOBAL_3D_BODY: &str =
    "let node_ = crate::AnyObject::Node(::std::rc::Rc::clone(this_));
if let ::std::option::Option::Some(node_) = node_ {
    ::star_script_runtime::nodes::translate_global_3d::<crate::classes::Host_>(&node_, x, y, z);
}";

/// `func look_at`: turns the node to look at a point of its parent's space.
const LOOK_AT_BODY: &str = "let node_ = crate::AnyObject::Node(::std::rc::Rc::clone(this_));
if let ::std::option::Option::Some(node_) = node_ {
    ::star_script_runtime::nodes::look_at::<crate::classes::Host_>(&node_, x, y, z);
}";

/// The methods of `Sprite` (playing the clips of its `.frames` file) and
/// of `Animator` (playing the animations of its `.anim` file).
const PLAYING_METHODS: [Method; 5] = [
    Method {
        name: "play",
        parameters: "name: ::std::string::String",
        arguments: "name",
        returns: "",
    },
    Method {
        name: "stop",
        parameters: "",
        arguments: "",
        returns: "",
    },
    Method {
        name: "is_playing",
        parameters: "",
        arguments: "",
        returns: " -> bool",
    },
    Method {
        name: "animation",
        parameters: "",
        arguments: "",
        returns: " -> ::std::string::String",
    },
    Method {
        name: "animation_finished",
        parameters: "name: ::std::string::String",
        arguments: "name",
        returns: "",
    },
];

/// `func play`: plays a clip of the sprite's `frames`.
const PLAY_BODY: &str = "let node_ = crate::AnyObject::Node(::std::rc::Rc::clone(this_));
if let ::std::option::Option::Some(node_) = node_ {
    ::star_script_runtime::animations::play::<crate::classes::Host_>(&node_, &name);
}";

/// `func stop`: stops the sprite's clip on its frame.
const STOP_BODY: &str = "let node_ = crate::AnyObject::Node(::std::rc::Rc::clone(this_));
if let ::std::option::Option::Some(node_) = node_ {
    ::star_script_runtime::animations::stop::<crate::classes::Host_>(&node_);
}";

/// `func is_playing`: whether the sprite's clip plays.
const IS_PLAYING_BODY: &str = "let node_ = crate::AnyObject::Node(::std::rc::Rc::clone(this_));
node_.is_some_and(|node_| ::star_script_runtime::animations::is_playing::<crate::classes::Host_>(&node_))";

/// `func animation`: the clip the sprite plays, or played last.
const ANIMATION_BODY: &str = "let node_ = crate::AnyObject::Node(::std::rc::Rc::clone(this_));
node_.map(|node_| ::star_script_runtime::animations::animation::<crate::classes::Host_>(&node_)).unwrap_or_default()";

/// `func animation_finished`: what a sprite or an animator does when an
/// animation ends, unless its script says: nothing.
const ANIMATION_FINISHED_BODY: &str = "";

/// The methods of `Animator`: those that play animations, and those of
/// its state machine.
const ANIMATOR_METHODS: [Method; 9] = [
    PLAYING_METHODS[0],
    PLAYING_METHODS[1],
    PLAYING_METHODS[2],
    PLAYING_METHODS[3],
    PLAYING_METHODS[4],
    Method {
        name: "set_value",
        parameters: "name: ::std::string::String, value: f32",
        arguments: "name, value",
        returns: "",
    },
    Method {
        name: "set_flag",
        parameters: "name: ::std::string::String, value: bool",
        arguments: "name, value",
        returns: "",
    },
    Method {
        name: "trigger",
        parameters: "name: ::std::string::String",
        arguments: "name",
        returns: "",
    },
    Method {
        name: "state",
        parameters: "",
        arguments: "",
        returns: " -> ::std::string::String",
    },
];

/// `func set_value` of `Animator`: sets a number of its state machine.
const SET_VALUE_BODY: &str = "let node_ = crate::AnyObject::Node(::std::rc::Rc::clone(this_));
if let ::std::option::Option::Some(node_) = node_ {
    ::star_script_runtime::machines::set_value::<crate::classes::Host_>(&node_, &name, value);
}";

/// `func set_flag` of `Animator`: sets a flag of its state machine.
const SET_FLAG_BODY: &str = "let node_ = crate::AnyObject::Node(::std::rc::Rc::clone(this_));
if let ::std::option::Option::Some(node_) = node_ {
    ::star_script_runtime::machines::set_flag::<crate::classes::Host_>(&node_, &name, value);
}";

/// `func trigger` of `Animator`: sets a trigger of its state machine for
/// this frame.
const TRIGGER_BODY: &str = "let node_ = crate::AnyObject::Node(::std::rc::Rc::clone(this_));
if let ::std::option::Option::Some(node_) = node_ {
    ::star_script_runtime::machines::trigger::<crate::classes::Host_>(&node_, &name);
}";

/// `func state` of `Animator`: the state its machine is in.
const STATE_BODY: &str = "let node_ = crate::AnyObject::Node(::std::rc::Rc::clone(this_));
node_.map(|node_| ::star_script_runtime::machines::state::<crate::classes::Host_>(&node_)).unwrap_or_default()";

/// `func play` of `Animator`: plays an animation of its `animations`.
const ANIMATOR_PLAY_BODY: &str = "let node_ = crate::AnyObject::Node(::std::rc::Rc::clone(this_));
if let ::std::option::Option::Some(node_) = node_ {
    ::star_script_runtime::tracks::play::<crate::classes::Host_>(&node_, &name);
}";

/// `func stop` of `Animator`: stops its animation where it is.
const ANIMATOR_STOP_BODY: &str = "let node_ = crate::AnyObject::Node(::std::rc::Rc::clone(this_));
if let ::std::option::Option::Some(node_) = node_ {
    ::star_script_runtime::tracks::stop::<crate::classes::Host_>(&node_);
}";

/// `func is_playing` of `Animator`: whether its animation plays.
const ANIMATOR_IS_PLAYING_BODY: &str = "let node_ = crate::AnyObject::Node(::std::rc::Rc::clone(this_));
node_.is_some_and(|node_| ::star_script_runtime::tracks::is_playing::<crate::classes::Host_>(&node_))";

/// `func animation` of `Animator`: the animation it plays, or played last.
const ANIMATOR_ANIMATION_BODY: &str = "let node_ = crate::AnyObject::Node(::std::rc::Rc::clone(this_));
node_.map(|node_| ::star_script_runtime::tracks::animation::<crate::classes::Host_>(&node_)).unwrap_or_default()";

/// An engine node class written from a description. Its own fields are a
/// type of `star_script_runtime`, shared with every way of running
/// StarScript.
struct NodeClass {
    name: &'static str,
    /// What the fields are, for the documentation of `Fields`.
    about: &'static str,
    /// The classes it extends, from `Node` down.
    ancestors: &'static [&'static str],
    /// The type of its own fields.
    fields: &'static str,
    /// The Rust expression that builds its own fields, from the arguments
    /// of its `init`.
    new_fields: &'static str,
    /// The arguments of its `init` after the name, which give their own
    /// fields their first values.
    parameters: &'static [(&'static str, &'static str)],
    methods: &'static [Method],
    /// The code of each of its methods, in the same order.
    bodies: &'static [&'static str],
}

const STRING: &str = "::std::string::String";

const SPRITE: NodeClass = NodeClass {
    name: "Sprite",
    about: "the image it shows and how",
    ancestors: &["Node"],
    fields: "::star_script_runtime::node_classes::SpriteFields<crate::classes::Host_>",
    new_fields: "Fields::new(texture)",
    parameters: &[("texture", STRING)],
    methods: &PLAYING_METHODS,
    bodies: &[
        PLAY_BODY,
        STOP_BODY,
        IS_PLAYING_BODY,
        ANIMATION_BODY,
        ANIMATION_FINISHED_BODY,
    ],
};

/// The methods of `Camera2D` and of `Camera3D`.
const CAMERA_METHODS: [Method; 1] = [Method {
    name: "shake",
    parameters: "strength: f32, seconds: f32",
    arguments: "strength, seconds",
    returns: "",
}];

/// `func shake`: shakes what the camera shows.
const SHAKE_BODY: &str = "HasFields::fields(&**this_).shake.start(strength, seconds);";

const CAMERA_2D: NodeClass = NodeClass {
    name: "Camera2D",
    about: "how much of the world it shows, whether it becomes the game's camera when it enters the game's tree, the node it follows and the limits of its view",
    ancestors: &["Node"],
    fields: "::star_script_runtime::node_classes::Camera2dFields",
    new_fields: "Fields::new()",
    parameters: &[],
    methods: &CAMERA_METHODS,
    bodies: &[SHAKE_BODY],
};

const BONE_2D: NodeClass = NodeClass {
    name: "Bone2D",
    about: "how far it reaches along its rotation",
    ancestors: &["Node"],
    fields: "::star_script_runtime::node_classes::BoneFields",
    new_fields: "Fields::new()",
    parameters: &[],
    methods: &[],
    bodies: &[],
};

const LIGHT_2D: NodeClass = NodeClass {
    name: "Light2D",
    about: "the kind of light it shines on the sprites, its color, how bright it is, how far it reaches and the cone of spots",
    ancestors: &["Node"],
    fields: "::star_script_runtime::node_classes::LightFields<crate::classes::Host_>",
    new_fields: "Fields::new_2d(kind)",
    parameters: &[("kind", STRING)],
    methods: &[],
    bodies: &[],
};

const ANIMATOR: NodeClass = NodeClass {
    name: "Animator",
    about: "the `.anim` file of the animations it plays on its parent and the nodes under it, the `.states` file of the machine that chooses them, and the one it plays",
    ancestors: &["Node"],
    fields: "::star_script_runtime::node_classes::AnimatorFields",
    new_fields: "Fields::new()",
    parameters: &[],
    methods: &ANIMATOR_METHODS,
    bodies: &[
        ANIMATOR_PLAY_BODY,
        ANIMATOR_STOP_BODY,
        ANIMATOR_IS_PLAYING_BODY,
        ANIMATOR_ANIMATION_BODY,
        ANIMATION_FINISHED_BODY,
        SET_VALUE_BODY,
        SET_FLAG_BODY,
        TRIGGER_BODY,
        STATE_BODY,
    ],
};

const NODE_3D: NodeClass = NodeClass {
    name: "Node3D",
    about: "its depth, its pitch and yaw (its roll is `rotation`) and its depth scale",
    ancestors: &["Node"],
    fields: "::star_script_runtime::nodes::Node3dFields",
    new_fields: "Fields::new()",
    parameters: &[],
    methods: &NODE_3D_METHODS,
    bodies: &[
        LOOK_AT_BODY,
        GLOBAL_Z_BODY,
        GLOBAL_POSITION_3D_BODY,
        SET_GLOBAL_POSITION_3D_BODY,
        TRANSLATE_3D_BODY,
        TRANSLATE_GLOBAL_3D_BODY,
    ],
};

const MESH: NodeClass = NodeClass {
    name: "Mesh",
    about: "the shape it shows, its sizes and its surface",
    ancestors: &["Node", "Node3D"],
    fields: "::star_script_runtime::node_classes::MeshFields<crate::classes::Host_>",
    new_fields: "Fields::new(shape)",
    parameters: &[("shape", STRING)],
    methods: &[],
    bodies: &[],
};

const MODEL: NodeClass = NodeClass {
    name: "Model",
    about: "the glTF file of the model it shows",
    ancestors: &["Node", "Node3D"],
    fields: "::star_script_runtime::node_classes::ModelFields",
    new_fields: "Fields::new(file)",
    parameters: &[("file", STRING)],
    methods: &[],
    bodies: &[],
};

const SOUND_PLAYER_METHODS: [Method; 3] = [
    PLAYING_METHODS[1],
    PLAYING_METHODS[2],
    Method {
        name: "play",
        parameters: "",
        arguments: "",
        returns: "",
    },
];

const SOUND_PLAYER: NodeClass = NodeClass {
    name: "SoundPlayer",
    about: "the sound file it plays, how loud, whether again and again and whether from the start",
    ancestors: &["Node"],
    fields: "::star_script_runtime::sound_players::SoundPlayerFields",
    new_fields: "Fields::new(sound)",
    parameters: &[("sound", STRING)],
    methods: &SOUND_PLAYER_METHODS,
    bodies: &[
        "HasFields::fields(&**this_).stop()",
        "HasFields::fields(&**this_).is_playing()",
        "HasFields::fields(&**this_).play()",
    ],
};

const LIGHT: NodeClass = NodeClass {
    name: "Light",
    about: "the kind of light it shines, its color, how bright it is, how far it reaches and the cone of spots",
    ancestors: &["Node", "Node3D"],
    fields: "::star_script_runtime::node_classes::LightFields<crate::classes::Host_>",
    new_fields: "Fields::new_3d(kind)",
    parameters: &[("kind", STRING)],
    methods: &[],
    bodies: &[],
};

const CAMERA_3D: NodeClass = NodeClass {
    name: "Camera3D",
    about: "how it flattens the world, how much it sees, whether it becomes the game's 3D camera when it enters the game's tree, and the node it follows and turns around",
    ancestors: &["Node", "Node3D"],
    fields: "::star_script_runtime::node_classes::Camera3dFields",
    new_fields: "Fields::new()",
    parameters: &[],
    methods: &CAMERA_METHODS,
    bodies: &[SHAKE_BODY],
};

/// The modules of `Sprite`, `Camera2D`, `Light2D`, `Animator`, `Bone2D`, `Node3D`,
/// `Mesh`, `Light` and `Camera3D`.
pub(super) fn node_class_modules(out: &mut Writer) {
    for class in [
        SPRITE,
        CAMERA_2D,
        LIGHT_2D,
        ANIMATOR,
        BONE_2D,
        NODE_3D,
        MESH,
        MODEL,
        SOUND_PLAYER,
        LIGHT,
        CAMERA_3D,
    ] {
        out.line("");
        module(out, &class);
    }
}

/// The methods each class of `ancestors` declares.
fn methods_of(class: &str) -> &'static [Method] {
    match class {
        "Node" => &NODE_METHODS,
        "Node3D" => &NODE_3D_METHODS,
        "Sprite" => &PLAYING_METHODS,
        "Animator" => &ANIMATOR_METHODS,
        "Camera2D" | "Camera3D" => &CAMERA_METHODS,
        _ => &[],
    }
}

fn module(out: &mut Writer, class: &NodeClass) {
    let name = class.name;
    let base = class.ancestors.last().copied().unwrap_or("Node");
    out.line(&format!("/// `class {name}`, provided by the engine."));
    out.open(&format!("pub mod {name} {{"));
    out.line("/// A reference to an object of this class or of a subclass.");
    out.line("pub type Ref = ::std::rc::Rc<dyn Object>;");
    out.line("");
    out.line(&format!("/// The fields of a {name}: {}.", class.about));
    out.line(&format!("pub type Fields = {};", class.fields));
    out.line("");
    out.line("/// Gives access to the fields of this class, in objects of any subclass.");
    out.open("pub trait HasFields {");
    out.line("fn fields(&self) -> &Fields;");
    out.close("}");
    out.line("");
    out.line("/// What objects of this class can do, beyond what their base can.");
    out.open(&format!(
        "pub trait Object: {CLASSES}::{base}::Object + HasFields {{"
    ));
    for method in class.methods {
        out.line(&format!("{};", signature(method)));
    }
    out.close("}");
    out.line("");
    object_methods(out);
    out.line("");
    methods(out, class);
    out.line("");
    instance(out, class);
    out.line("");
    constructor(out, class);
    out.close("}");
}

/// `==` and `to_string()` of objects of a node class: the versions of
/// `Node`, which its objects may override.
fn object_methods(out: &mut Writer) {
    out.line("/// `==` and `to_string()` of objects of this class: the version of");
    out.line("/// their class.");
    out.open("impl ::star_script_runtime::ObjectMethods for dyn Object {");
    out.open("fn equals_(this: &::std::rc::Rc<Self>, other: &::std::rc::Rc<Self>) -> bool {");
    out.line(&format!(
        "{CLASSES}::Node::Object::equals(::std::rc::Rc::clone(this), ::std::rc::Rc::clone(other) as {CLASSES}::Node::Ref)"
    ));
    out.close("}");
    out.line("");
    out.open("fn to_string_(this: &::std::rc::Rc<Self>) -> ::std::string::String {");
    out.line(&format!(
        "{CLASSES}::Node::Object::to_string(::std::rc::Rc::clone(this))"
    ));
    out.close("}");
    out.close("}");
}

/// `fn name(self: Rc<Self>, parameters…) -> Type`
fn signature(method: &Method) -> String {
    let separator = if method.parameters.is_empty() {
        ""
    } else {
        ", "
    };
    format!(
        "fn {}(self: ::std::rc::Rc<Self>{separator}{}){}",
        method.name, method.parameters, method.returns
    )
}

fn methods(out: &mut Writer, class: &NodeClass) {
    out.line("/// The code of the methods of this class.");
    out.line("pub struct Methods;");
    if class.methods.is_empty() {
        return;
    }
    out.line("");
    out.open("impl Methods {");
    for (method, body) in class.methods.iter().zip(class.bodies) {
        let separator = if method.parameters.is_empty() {
            ""
        } else {
            ", "
        };
        out.line(&format!("/// `func {}`", method.name));
        out.open(&format!(
            "pub fn {}(this_: &Ref{separator}{}){} {{",
            method.name, method.parameters, method.returns
        ));
        for line in body.lines() {
            out.line(line);
        }
        out.close("}");
    }
    out.close("}");
}

/// The objects created as this class, with the fields of each class of its
/// hierarchy, and the methods of each one.
fn instance(out: &mut Writer, class: &NodeClass) {
    let hierarchy: Vec<&str> = class
        .ancestors
        .iter()
        .copied()
        .chain([class.name])
        .collect();
    out.line("/// An object created as this class (not as a subclass).");
    out.open("pub struct Instance {");
    for member in &hierarchy {
        out.line(&format!("pub {member}: {CLASSES}::{member}::Fields,"));
    }
    out.close("}");
    for member in &hierarchy {
        out.line("");
        out.open(&format!(
            "impl {CLASSES}::{member}::HasFields for Instance {{"
        ));
        out.line(&format!(
            "fn fields(&self) -> &{CLASSES}::{member}::Fields {{ &self.{member} }}"
        ));
        out.close("}");
    }
    out.line("");
    out.open("impl crate::AnyObject for Instance {");
    out.line(&format!(
        "fn describe_(self: ::std::rc::Rc<Self>) -> ::std::string::String {{ ::star_script_runtime::describe::node(\"{}\", &self.Node.name.get()) }}",
        class.name
    ));
    for member in &hierarchy {
        out.line(&format!(
            "fn {member}(self: ::std::rc::Rc<Self>) -> ::std::option::Option<{CLASSES}::{member}::Ref> {{ ::std::option::Option::Some(self) }}"
        ));
    }
    out.close("}");
    for member in &hierarchy {
        let own = if *member == class.name {
            class.methods
        } else {
            methods_of(member)
        };
        out.line("");
        out.open(&format!("impl {CLASSES}::{member}::Object for Instance {{"));
        for method in own {
            let separator = if method.arguments.is_empty() {
                ""
            } else {
                ", "
            };
            out.line(&format!(
                "{} {{ {CLASSES}::{member}::Methods::{}(&(self as {CLASSES}::{member}::Ref){separator}{}) }}",
                signature(method),
                method.name,
                method.arguments
            ));
        }
        if *member == "Node" {
            let copies: Vec<String> = hierarchy
                .iter()
                .map(|part| format!("{part}: self.{part}.copy()"))
                .collect();
            out.line(&format!(
                "fn duplicate_(self: ::std::rc::Rc<Self>) -> {CLASSES}::Node::Ref {{ ::std::rc::Rc::new(Instance {{ {} }}) }}",
                copies.join(", ")
            ));
        }
        out.close("}");
    }
}

/// `init_`, which builds the object from the fields of each class of its
/// hierarchy, and `new`.
fn constructor(out: &mut Writer, class: &NodeClass) {
    let mut parameters = String::new();
    let mut arguments = String::new();
    for (name, ty) in class.parameters {
        for piece in [", ", name, ": ", ty] {
            parameters.push_str(piece);
        }
        arguments.push_str(", ");
        arguments.push_str(name);
    }
    let base = class.ancestors.last().copied().unwrap_or("Node");
    let field_types: Vec<String> = class
        .ancestors
        .iter()
        .map(|ancestor| format!("{CLASSES}::{ancestor}::Fields"))
        .chain(["Fields".to_owned()])
        .collect();
    let bases: Vec<String> = (0..class.ancestors.len())
        .map(|index| format!("base{index}_"))
        .collect();
    out.line("/// Prepares an object of this class: `make_` builds it from the fields");
    out.line("/// of each class of its hierarchy, from `Node` down.");
    out.open(&format!(
        "pub fn init_<O: Object + 'static>(name: ::std::string::String{parameters}, make_: impl FnOnce({}) -> ::std::rc::Rc<O>) -> ::std::rc::Rc<O> {{",
        field_types.join(", ")
    ));
    out.line(&format!("let fields_ = {};", class.new_fields));
    out.line(&format!(
        "{CLASSES}::{base}::init_(name, move |{}| make_({}, fields_))",
        bases.join(", "),
        bases.join(", ")
    ));
    out.close("}");
    out.line("");
    let pieces: Vec<String> = (0..=class.ancestors.len())
        .map(|index| format!("fields{index}_"))
        .collect();
    let members: Vec<String> = class
        .ancestors
        .iter()
        .chain([&class.name])
        .zip(&pieces)
        .map(|(member, piece)| format!("{member}: {piece}"))
        .collect();
    out.line("/// Creates an object of this class.");
    out.open(&format!(
        "pub fn new(name: ::std::string::String{parameters}) -> Ref {{"
    ));
    out.line(&format!(
        "init_(name{arguments}, |{}| ::std::rc::Rc::new(Instance {{ {} }}))",
        pieces.join(", "),
        members.join(", ")
    ));
    out.close("}");
}
