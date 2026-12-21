//! Cameras as parts of nodes: what a scene says about the points of view of
//! its game, and their `[node.camera]` and `[node.camera_3d]` tables.

use std::f32::consts::{FRAC_PI_4, PI};

use serde::{Deserialize, Serialize};
use star_core::{EngineError, EngineResult};
use star_math::Vec2;
use star_render::{DEFAULT_2D_VIEW_HEIGHT, DEFAULT_VERTICAL_FOV, Projection};

/// World units a 3D camera in a parallel view shows from the bottom to the
/// top of the window, unless told otherwise.
pub const DEFAULT_3D_VIEW_SIZE: f32 = 10.0;
/// Which way an oblique 3D camera draws depth unless told otherwise: up
/// and to the right, at 45 degrees.
pub const DEFAULT_OBLIQUE_ANGLE: f32 = FRAC_PI_4;
/// How far an oblique 3D camera moves farther things unless told
/// otherwise: half their depth, the cabinet view, which looks natural.
pub const DEFAULT_OBLIQUE_DEPTH: f32 = 0.5;

/// The node a camera goes after in StarScript's games: a game written in
/// Rust moves its cameras itself.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct CameraFollow {
    /// The name of the node; it follows nothing while empty.
    pub target: String,
    /// The seconds it takes to go about two thirds of the way to the node,
    /// 0 or more: it stays on it at 0.
    pub smoothing: f32,
    /// How far from the node it stays, in world units.
    pub offset: Vec2,
}

/// A 2D node the game can be seen from: the window is centered on it.
#[derive(Debug, Clone, PartialEq)]
pub struct Camera2dNode {
    /// World units shown from the bottom to the top of the window; the
    /// width follows the window's shape. It must be positive.
    pub view_height: f32,
    /// Whether the game is seen from it as soon as it enters the game.
    pub main: bool,
    /// The node it follows.
    pub follow: CameraFollow,
}

impl Default for Camera2dNode {
    fn default() -> Self {
        Self {
            view_height: DEFAULT_2D_VIEW_HEIGHT,
            main: false,
            follow: CameraFollow::default(),
        }
    }
}

/// How a 3D camera flattens the world onto the window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CameraProjection {
    /// Distant things look smaller, as eyes see them.
    #[default]
    Perspective,
    /// Things keep their size at any distance: isometric, dimetric and
    /// other views where parallel lines stay parallel.
    Orthographic,
    /// As orthographic, with depth drawn moved to a side: cavalier,
    /// cabinet and military views.
    Oblique,
}

impl CameraProjection {
    /// Every projection, in the order they are offered.
    pub const ALL: [Self; 3] = [Self::Perspective, Self::Orthographic, Self::Oblique];

    /// The word scenes and StarScript write for it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Perspective => "perspective",
            Self::Orthographic => "orthographic",
            Self::Oblique => "oblique",
        }
    }

    /// The projection written `name`, if it is one.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|projection| projection.name() == name)
    }
}

/// A 3D node the game can be seen from, looking along its -z axis.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Camera3dNode {
    /// How it flattens the world: which of the other fields it uses.
    pub projection: CameraProjection,
    /// How wide it sees from the bottom to the top in perspective, in
    /// radians: more than 0 and less than a half turn.
    pub fov: f32,
    /// World units it shows from the bottom to the top of the window in
    /// the parallel projections: more than 0.
    pub size: f32,
    /// Which way depth is drawn in the oblique projection, in radians from
    /// the right towards the top.
    pub oblique_angle: f32,
    /// How far farther things are drawn moved in the oblique projection,
    /// in world units for each unit of depth: 0 or more.
    pub oblique_depth: f32,
    /// Whether the game is seen from it as soon as it enters the game.
    pub main: bool,
}

impl Camera3dNode {
    /// How the renderer projects what the camera sees.
    #[must_use]
    pub const fn render_projection(&self) -> Projection {
        match self.projection {
            CameraProjection::Perspective => Projection::Perspective {
                vertical_fov: self.fov,
            },
            CameraProjection::Orthographic => Projection::Parallel {
                view_height: self.size,
                oblique_angle: 0.0,
                oblique_depth: 0.0,
            },
            CameraProjection::Oblique => Projection::Parallel {
                view_height: self.size,
                oblique_angle: self.oblique_angle,
                oblique_depth: self.oblique_depth,
            },
        }
    }
}

impl Default for Camera3dNode {
    fn default() -> Self {
        Self {
            projection: CameraProjection::Perspective,
            fov: DEFAULT_VERTICAL_FOV,
            size: DEFAULT_3D_VIEW_SIZE,
            oblique_angle: DEFAULT_OBLIQUE_ANGLE,
            oblique_depth: DEFAULT_OBLIQUE_DEPTH,
            main: false,
        }
    }
}

/// A `[node.camera]` table; what it leaves out takes its default.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Camera2dData {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    view_height: Option<f32>,
    #[serde(default, skip_serializing_if = "is_false")]
    main: bool,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    follow: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    smoothing: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    follow_x: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    follow_y: Option<f32>,
}

/// A `[node.camera_3d]` table; what it leaves out takes its default.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Camera3dData {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    projection: Option<CameraProjection>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    fov: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    size: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    oblique_angle: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    oblique_depth: Option<f32>,
    #[serde(default, skip_serializing_if = "is_false")]
    main: bool,
}

#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde passes the field by reference"
)]
const fn is_false(value: &bool) -> bool {
    !*value
}

impl Camera2dData {
    pub(crate) fn to_camera(&self) -> EngineResult<Camera2dNode> {
        let view_height = self.view_height.unwrap_or(DEFAULT_2D_VIEW_HEIGHT);
        if !(view_height.is_finite() && view_height > 0.0) {
            return Err(EngineError::Scene(format!(
                "a camera must show a positive height, not {view_height}"
            )));
        }
        Ok(Camera2dNode {
            view_height,
            main: self.main,
            follow: self.to_follow()?,
        })
    }

    fn to_follow(&self) -> EngineResult<CameraFollow> {
        let smoothing = self.smoothing.unwrap_or_default();
        if !(smoothing.is_finite() && smoothing >= 0.0) {
            return Err(EngineError::Scene(format!(
                "a camera must follow with a smoothing of 0 or more seconds, not {smoothing}"
            )));
        }
        let offset = Vec2::new(
            self.follow_x.unwrap_or_default(),
            self.follow_y.unwrap_or_default(),
        );
        if !(offset.x.is_finite() && offset.y.is_finite()) {
            return Err(EngineError::Scene(format!(
                "a camera must stay at a finite distance of what it follows, not ({}, {})",
                offset.x, offset.y
            )));
        }
        Ok(CameraFollow {
            target: self.follow.clone(),
            smoothing,
            offset,
        })
    }

    pub(crate) fn from_camera(camera: &Camera2dNode) -> Self {
        let unless_zero = |value: f32| (value != 0.0).then_some(value);
        Self {
            view_height: (camera.view_height != DEFAULT_2D_VIEW_HEIGHT)
                .then_some(camera.view_height),
            main: camera.main,
            follow: camera.follow.target.clone(),
            smoothing: unless_zero(camera.follow.smoothing),
            follow_x: unless_zero(camera.follow.offset.x),
            follow_y: unless_zero(camera.follow.offset.y),
        }
    }
}

impl Camera3dData {
    pub(crate) fn to_camera(&self) -> EngineResult<Camera3dNode> {
        let fov = self.fov.unwrap_or(DEFAULT_VERTICAL_FOV);
        if !(fov.is_finite() && fov > 0.0 && fov < PI) {
            return Err(camera_error(&format!(
                "see more than 0 and less than {PI} radians, not {fov}"
            )));
        }
        let size = self.size.unwrap_or(DEFAULT_3D_VIEW_SIZE);
        if !(size.is_finite() && size > 0.0) {
            return Err(camera_error(&format!("show a positive size, not {size}")));
        }
        let oblique_angle = self.oblique_angle.unwrap_or(DEFAULT_OBLIQUE_ANGLE);
        if !oblique_angle.is_finite() {
            return Err(camera_error(&format!(
                "draw depth at a finite angle, not {oblique_angle}"
            )));
        }
        let oblique_depth = self.oblique_depth.unwrap_or(DEFAULT_OBLIQUE_DEPTH);
        if !(oblique_depth.is_finite() && oblique_depth >= 0.0) {
            return Err(camera_error(&format!(
                "draw depth 0 or more times as long, not {oblique_depth}"
            )));
        }
        Ok(Camera3dNode {
            projection: self.projection.unwrap_or_default(),
            fov,
            size,
            oblique_angle,
            oblique_depth,
            main: self.main,
        })
    }

    pub(crate) fn from_camera(camera: Camera3dNode) -> Self {
        // Exactly the default is left out; any other value is written.
        let unless =
            |value: f32, default: f32| (value.to_bits() != default.to_bits()).then_some(value);
        Self {
            projection: (camera.projection != CameraProjection::default())
                .then_some(camera.projection),
            fov: unless(camera.fov, DEFAULT_VERTICAL_FOV),
            size: unless(camera.size, DEFAULT_3D_VIEW_SIZE),
            oblique_angle: unless(camera.oblique_angle, DEFAULT_OBLIQUE_ANGLE),
            oblique_depth: unless(camera.oblique_depth, DEFAULT_OBLIQUE_DEPTH),
            main: camera.main,
        }
    }
}

/// The error of a 3D camera that cannot `rule`.
fn camera_error(rule: &str) -> EngineError {
    EngineError::Scene(format!("a 3D camera must {rule}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn camera_2d(text: &str) -> EngineResult<Camera2dNode> {
        toml::from_str::<Camera2dData>(text).unwrap().to_camera()
    }

    fn camera_3d(text: &str) -> EngineResult<Camera3dNode> {
        toml::from_str::<Camera3dData>(text).unwrap().to_camera()
    }

    #[test]
    fn empty_tables_give_the_default_cameras() {
        assert_eq!(camera_2d("").unwrap(), Camera2dNode::default());
        assert_eq!(camera_3d("").unwrap(), Camera3dNode::default());
    }

    #[test]
    fn tables_give_their_sizes_and_whether_they_are_main() {
        assert_eq!(
            camera_2d("view_height = 10.0\nmain = true").unwrap(),
            Camera2dNode {
                view_height: 10.0,
                main: true,
                ..Camera2dNode::default()
            }
        );
        assert_eq!(camera_3d("fov = 1.2").unwrap().fov, 1.2);
    }

    #[test]
    fn sizes_that_show_nothing_are_scene_errors() {
        for text in [
            "view_height = 0.0",
            "view_height = -3.0",
            "view_height = nan",
            "smoothing = -1.0",
            "smoothing = nan",
            "follow_x = inf",
        ] {
            assert!(
                matches!(camera_2d(text), Err(EngineError::Scene(_))),
                "{text}"
            );
        }
        for text in [
            "fov = 0.0",
            "fov = 3.2",
            "fov = inf",
            "size = 0.0",
            "oblique_angle = nan",
            "oblique_depth = -1.0",
        ] {
            assert!(
                matches!(camera_3d(text), Err(EngineError::Scene(_))),
                "{text}"
            );
        }
    }

    #[test]
    fn written_tables_leave_out_the_defaults_and_read_back_the_same() {
        let wide = Camera3dNode {
            fov: 1.5,
            main: true,
            ..Camera3dNode::default()
        };
        let cavalier = Camera3dNode {
            projection: CameraProjection::Oblique,
            size: 6.0,
            oblique_angle: 0.3,
            oblique_depth: 1.0,
            ..Camera3dNode::default()
        };

        let default_text = toml::to_string(&Camera2dData::from_camera(&Camera2dNode::default()));
        let wide_text = toml::to_string(&Camera3dData::from_camera(wide)).unwrap();

        assert_eq!(default_text.unwrap(), "");
        assert_eq!(camera_3d(&wide_text).unwrap(), wide);
        let cavalier_text = toml::to_string(&Camera3dData::from_camera(cavalier)).unwrap();
        assert!(
            cavalier_text.contains("projection = \"oblique\""),
            "{cavalier_text}"
        );
        assert_eq!(camera_3d(&cavalier_text).unwrap(), cavalier);
    }

    #[test]
    fn cameras_keep_what_they_follow() {
        let trailing = Camera2dNode {
            follow: CameraFollow {
                target: "Hero".to_owned(),
                smoothing: 0.25,
                offset: Vec2::new(0.0, 1.5),
            },
            ..Camera2dNode::default()
        };

        let text = toml::to_string(&Camera2dData::from_camera(&trailing)).unwrap();

        assert_eq!(
            text,
            "follow = \"Hero\"\nsmoothing = 0.25\nfollow_y = 1.5\n"
        );
        assert_eq!(camera_2d(&text).unwrap(), trailing);
    }

    #[test]
    fn projections_are_named_by_their_words() {
        for projection in CameraProjection::ALL {
            assert_eq!(
                CameraProjection::from_name(projection.name()),
                Some(projection)
            );
        }
        assert_eq!(CameraProjection::from_name("fisheye"), None);
        assert!(toml::from_str::<Camera3dData>("projection = \"fisheye\"").is_err());
    }

    #[test]
    fn cameras_give_the_renderer_their_projection() {
        let flat = Camera3dNode {
            projection: CameraProjection::Orthographic,
            size: 8.0,
            ..Camera3dNode::default()
        };

        assert_eq!(
            Camera3dNode::default().render_projection(),
            Projection::Perspective {
                vertical_fov: DEFAULT_VERTICAL_FOV
            }
        );
        assert_eq!(
            flat.render_projection(),
            Projection::Parallel {
                view_height: 8.0,
                oblique_angle: 0.0,
                oblique_depth: 0.0
            }
        );
    }
}
