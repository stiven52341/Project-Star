//! Support code for the Rust generated from StarScript.
//!
//! Generated games depend on this crate; StarScript programmers never see
//! it. It provides what the language needs beyond plain Rust: shared lists,
//! object fields that can change through shared references, equality as
//! StarScript defines it, the state of the game's input actions, the scenes
//! a game loads, the sounds it plays, coroutines (`async` methods), `parallel` functions, and the few
//! runtime errors that cannot be caught at compile time.
//!
//! It has no dependencies, so a game built from StarScript only needs the
//! Rust toolchain and the engine.

pub mod animations;
pub mod audio;
pub mod bodies;
pub mod calls;
pub mod cameras;
pub mod color;
pub mod describe;
mod equality;
mod fault;
mod field;
pub mod fps;
pub mod game;
pub mod image_settings;
pub mod input;
mod list;
pub mod machines;
pub mod node_classes;
pub mod nodes;
mod objects;
mod operations;
mod orbits;
pub mod parallel;
pub mod placement;
mod plain;
pub mod poses;
pub mod properties;
pub mod scene_fields;
pub mod scene_tree;
pub mod scenes;
pub mod shake;
pub mod sound_players;
pub mod tasks;
#[cfg(test)]
mod test_host;
pub mod tracks;
pub mod tweens;
pub mod vectors;

pub use describe::Describe;
pub use equality::StarEq;
pub use fault::{
    RuntimeError, copy_of_class, fault, not_null, proven, still_checked, try_copy_of_class,
    try_not_null, try_still_checked,
};
pub use field::Field;
pub use list::{List, try_index};
pub use objects::{ObjectMethods, same_object};
pub use operations::{
    Integer, concat, float_to_string, int_divide, int_remainder, print, text_length,
    try_int_divide, try_int_remainder,
};
pub use plain::Plain;
pub use tasks::Task;
