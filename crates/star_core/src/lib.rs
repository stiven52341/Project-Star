//! Core primitives shared by every ProjectStar crate.
//!
//! This crate must stay dependency-free and platform-agnostic.

pub mod compressed_image;
pub mod error;
pub mod image;
pub mod model;
pub mod sound;
pub mod time;
pub mod version;

pub use compressed_image::{BlockFormat, CompressedImage};
pub use error::{EngineError, EngineResult};
pub use image::{Image, Rgba8};
pub use model::{
    Joint, JointChannel, JointPose, JointProperty, Model, ModelAnimation, ModelMaterial, ModelPart,
    ModelVertex, Skeleton,
};
pub use sound::Sound;
pub use time::Time;
pub use version::{ENGINE_NAME, ENGINE_VERSION};
