//! Profiles of 3D cameras: the projection and the turn of the classic
//! views of games and technical drawing, applied to a `Camera3D` at once.
//! They only turn the node, so the camera stays where it was placed.

use std::f32::consts::{FRAC_PI_2, FRAC_PI_4, FRAC_PI_6};

use star_engine::prelude::{Quat, Vec3};
use star_engine::star_scene::{Camera3dNode, CameraProjection, Transform3D};

/// How far an isometric camera looks down: the angle whose tangent is
/// `1/√2`, so the three axes are drawn equally long.
const ISOMETRIC_PITCH: f32 = -0.615_479_7;
/// How far a dimetric camera looks down: 30 degrees, so the floor's
/// diagonals are drawn twice as wide as tall (the 2:1 of pixel art).
const DIMETRIC_PITCH: f32 = -FRAC_PI_6;
/// How far a trimetric camera looks down.
const TRIMETRIC_PITCH: f32 = -FRAC_PI_6;
/// How far a trimetric camera turns to a side: less than 45 degrees, so
/// each of the three axes is drawn with its own length.
const TRIMETRIC_YAW: f32 = FRAC_PI_6;
/// Which way cavalier and cabinet views draw depth: up and to the right.
const OBLIQUE_ANGLE: f32 = FRAC_PI_4;
/// How long cavalier and military views draw depth: as long as it is.
const FULL_DEPTH: f32 = 1.0;
/// How long a cabinet view draws depth: half as long, which looks natural.
const HALF_DEPTH: f32 = 0.5;

/// A classic view a 3D camera can be given.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CameraProfile {
    /// Orthographic, turned 45 degrees and looking down so the three axes
    /// look alike.
    Isometric,
    /// Orthographic, turned 45 degrees and looking 30 degrees down: the
    /// 2:1 view of pixel art games.
    Dimetric,
    /// Orthographic, turned so each axis is drawn differently.
    Trimetric,
    /// Orthographic, looking straight ahead: a front or side view.
    Front,
    /// Oblique: a front view with depth drawn at 45 degrees, full length.
    Cavalier,
    /// Oblique: a front view with depth drawn at 45 degrees, half length.
    Cabinet,
    /// Oblique: the floor in its true shape, turned 45 degrees, with
    /// heights drawn upwards (planometric).
    Military,
}

impl CameraProfile {
    /// Every profile, in the order they are offered.
    pub(crate) const ALL: [Self; 7] = [
        Self::Isometric,
        Self::Dimetric,
        Self::Trimetric,
        Self::Front,
        Self::Cavalier,
        Self::Cabinet,
        Self::Military,
    ];

    /// Gives `camera` this profile's projection and turns its node's
    /// `transform` (if it has one) as the profile says, without roll. The
    /// camera's size and field of view are kept.
    pub(crate) fn apply(self, camera: &mut Camera3dNode, transform: Option<&mut Transform3D>) {
        let (projection, oblique_angle, oblique_depth) = self.projection();
        camera.projection = projection;
        if projection == CameraProjection::Oblique {
            camera.oblique_angle = oblique_angle;
            camera.oblique_depth = oblique_depth;
        }
        if let Some(transform) = transform {
            let (pitch, yaw) = self.turn();
            transform.rotation = Quat::from_euler(Vec3::new(pitch, yaw, 0.0));
        }
    }

    /// The projection, and for oblique ones the angle and length of depth.
    const fn projection(self) -> (CameraProjection, f32, f32) {
        match self {
            Self::Isometric | Self::Dimetric | Self::Trimetric | Self::Front => {
                (CameraProjection::Orthographic, 0.0, 0.0)
            }
            Self::Cavalier => (CameraProjection::Oblique, OBLIQUE_ANGLE, FULL_DEPTH),
            Self::Cabinet => (CameraProjection::Oblique, OBLIQUE_ANGLE, HALF_DEPTH),
            // Looking ahead, depth drawn straight up is the floor seen from
            // above, and heights stay upright.
            Self::Military => (CameraProjection::Oblique, FRAC_PI_2, FULL_DEPTH),
        }
    }

    /// How far the camera looks down (pitch) and turns to a side (yaw).
    const fn turn(self) -> (f32, f32) {
        match self {
            Self::Isometric => (ISOMETRIC_PITCH, FRAC_PI_4),
            Self::Dimetric => (DIMETRIC_PITCH, FRAC_PI_4),
            Self::Trimetric => (TRIMETRIC_PITCH, TRIMETRIC_YAW),
            Self::Front | Self::Cavalier | Self::Cabinet => (0.0, 0.0),
            Self::Military => (0.0, FRAC_PI_4),
        }
    }
}

#[cfg(test)]
mod tests {
    use star_engine::prelude::Mat4;

    use super::*;

    const EPSILON: f32 = 1e-5;

    /// How long each world axis is drawn by a camera turned as `profile`
    /// says, looking along its -z.
    fn drawn_axes(profile: CameraProfile) -> [f32; 3] {
        let (pitch, yaw) = profile.turn();
        let turn = Quat::from_euler(Vec3::new(pitch, yaw, 0.0)).to_mat4();
        let Some(view) = turn.inverse() else {
            panic!("a turn can be undone");
        };
        [Vec3::new(1.0, 0.0, 0.0), Vec3::UP, Vec3::new(0.0, 0.0, 1.0)].map(|axis| {
            let seen = view.transform_point(axis);
            (seen.x * seen.x + seen.y * seen.y).sqrt()
        })
    }

    #[test]
    fn isometric_cameras_draw_the_three_axes_alike() {
        let [x, y, z] = drawn_axes(CameraProfile::Isometric);

        assert!(
            (x - y).abs() < EPSILON && (y - z).abs() < EPSILON,
            "{x} {y} {z}"
        );
    }

    #[test]
    fn dimetric_and_trimetric_cameras_draw_two_and_none_alike() {
        let [wide, tall, deep] = drawn_axes(CameraProfile::Dimetric);
        let lengths = drawn_axes(CameraProfile::Trimetric);

        assert!((wide - deep).abs() < EPSILON && (wide - tall).abs() > 0.01);
        for (first, second) in [(0, 1), (1, 2), (0, 2)] {
            assert!(
                (lengths[first] - lengths[second]).abs() > 0.01,
                "{lengths:?}"
            );
        }
    }

    #[test]
    fn dimetric_floors_are_twice_as_wide_as_tall() {
        let (pitch, yaw) = CameraProfile::Dimetric.turn();
        let turn = Quat::from_euler(Vec3::new(pitch, yaw, 0.0)).to_mat4();
        let view = turn.inverse().unwrap_or(Mat4::IDENTITY);

        // The floor's diagonals, along x + z and x - z.
        let across = view.transform_point(Vec3::new(1.0, 0.0, -1.0));
        let along = view.transform_point(Vec3::new(1.0, 0.0, 1.0));

        assert!((across.x.abs() - 2.0 * along.y.abs()).abs() < EPSILON);
    }

    #[test]
    fn profiles_set_the_projection_and_turn_but_keep_place_and_sizes() {
        let mut camera = Camera3dNode {
            size: 7.0,
            fov: 1.2,
            ..Camera3dNode::default()
        };
        let mut transform = Transform3D::from_position(Vec3::new(1.0, 2.0, 3.0));

        CameraProfile::Cavalier.apply(&mut camera, Some(&mut transform));

        assert_eq!(camera.projection, CameraProjection::Oblique);
        assert!((camera.oblique_angle - OBLIQUE_ANGLE).abs() < EPSILON);
        assert!((camera.oblique_depth - FULL_DEPTH).abs() < EPSILON);
        assert!((camera.size - 7.0).abs() < EPSILON && (camera.fov - 1.2).abs() < EPSILON);
        assert_eq!(transform.position, Vec3::new(1.0, 2.0, 3.0));

        CameraProfile::Isometric.apply(&mut camera, Some(&mut transform));

        assert_eq!(camera.projection, CameraProjection::Orthographic);
        let angles = transform.rotation.to_euler();
        assert!((angles.x - ISOMETRIC_PITCH).abs() < EPSILON);
        assert!((angles.y - FRAC_PI_4).abs() < EPSILON && angles.z.abs() < EPSILON);
        // Without a transform, only the projection changes.
        CameraProfile::Cabinet.apply(&mut camera, None);
        assert!((camera.oblique_depth - HALF_DEPTH).abs() < EPSILON);
    }

    #[test]
    fn military_views_draw_depth_straight_up_from_a_level_camera() {
        let mut camera = Camera3dNode::default();
        let mut transform = Transform3D::IDENTITY;

        CameraProfile::Military.apply(&mut camera, Some(&mut transform));

        assert!((camera.oblique_angle - FRAC_PI_2).abs() < EPSILON);
        assert!(transform.rotation.to_euler().x.abs() < EPSILON);
    }
}
