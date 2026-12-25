//! Point of view from which a frame is drawn.

use std::f32::consts::FRAC_PI_3;

use star_math::{Mat4, Vec2, Vec3};
use star_platform::WindowSize;

use crate::screen_fit::{ScreenArea, ScreenFit};

/// Closest distance to the camera that is still drawn.
const NEAR_PLANE: f32 = 0.1;
/// Farthest distance from the camera that is still drawn.
const FAR_PLANE: f32 = 1000.0;
/// How far a 2D camera sits in front of the `z = 0` plane it looks at.
const CAMERA_2D_DISTANCE: f32 = 10.0;
/// World units visible from the bottom to the top of the screen by default.
pub const DEFAULT_2D_VIEW_HEIGHT: f32 = 2.0;
/// 60 degrees: a natural-looking default field of view.
pub const DEFAULT_VERTICAL_FOV: f32 = FRAC_PI_3;

/// How the camera flattens the 3D world onto the screen.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Projection {
    /// Objects keep their size at any distance. Used for 2D games.
    Orthographic {
        /// World units visible from the bottom to the top of the screen.
        view_height: f32,
    },
    /// Distant objects look smaller. Used for 3D games.
    Perspective {
        /// Vertical field of view, in radians.
        vertical_fov: f32,
    },
    /// Objects keep their size at any distance, and the camera sees as far
    /// behind it as in front of it: it only marks the middle of the view.
    /// Used for 3D games drawn in isometric, cavalier and other parallel
    /// views.
    Parallel {
        /// World units visible from the bottom to the top of the screen.
        view_height: f32,
        /// Which way on the screen depth is drawn, in radians from the
        /// right towards the top: farther things are moved that way.
        oblique_angle: f32,
        /// How far farther things are moved, in world units on the screen
        /// for each unit of depth: 0 for an orthographic view, 1 for a
        /// cavalier one and 0.5 for a cabinet one.
        oblique_depth: f32,
    },
}

/// A camera looking from `position` towards `target`, with +Y as up.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Camera {
    /// Where the camera is.
    pub position: Vec3,
    /// Point the camera looks at.
    pub target: Vec3,
    /// How the scene is projected onto the screen.
    pub projection: Projection,
}

impl Camera {
    /// 2D camera looking at the `z = 0` plane, centered on the origin, that
    /// shows `view_height` world units vertically. The visible width follows
    /// the window's aspect ratio, so shapes never look stretched.
    #[must_use]
    pub const fn new_2d(view_height: f32) -> Self {
        Self {
            position: Vec3::new(0.0, 0.0, CAMERA_2D_DISTANCE),
            target: Vec3::ZERO,
            projection: Projection::Orthographic { view_height },
        }
    }

    /// 3D perspective camera at `position` looking at `target`.
    #[must_use]
    pub const fn new_3d(position: Vec3, target: Vec3) -> Self {
        Self {
            position,
            target,
            projection: Projection::Perspective {
                vertical_fov: DEFAULT_VERTICAL_FOV,
            },
        }
    }

    /// 2D camera centered on `center` of the `z = 0` plane, showing
    /// `view_height` world units vertically, as [`Camera::new_2d`].
    #[must_use]
    pub const fn centered_2d(center: Vec2, view_height: f32) -> Self {
        let mut camera = Self::new_2d(view_height);
        camera.position.x = center.x;
        camera.position.y = center.y;
        camera.target.x = center.x;
        camera.target.y = center.y;
        camera
    }

    /// 3D camera placed and turned by `transform`, looking along its -Z
    /// axis, that shows the world as `projection` says. Its roll is
    /// ignored: +Y stays up, so the view never tilts.
    #[must_use]
    pub fn along_transform(transform: Mat4, projection: Projection) -> Self {
        let position = transform.translation();
        let [_, _, backward, _] = transform.to_columns();
        let forward = Vec3::new(-backward[0], -backward[1], -backward[2]);
        Self {
            position,
            target: position + forward,
            projection,
        }
    }

    /// This camera moved across its view by `offset`, to the right and up
    /// as they are seen, looking the same way. One that looks nowhere, or
    /// straight up or down, stays where it is, as it shows nothing.
    #[must_use]
    pub fn moved_across(self, offset: Vec2) -> Self {
        let forward = self.target - self.position;
        let Some(right) = forward.cross(Vec3::UP).normalized() else {
            return self;
        };
        let Some(up) = right.cross(forward).normalized() else {
            return self;
        };
        let moved = right * offset.x + up * offset.y;
        Self {
            position: self.position + moved,
            target: self.target + moved,
            ..self
        }
    }

    /// This camera as it shows on a screen `aspect` wide for its height,
    /// for a game made as `fit` says: a taller view if the screen is
    /// taller than the game's and the width is kept.
    #[must_use]
    pub fn fitted(self, fit: ScreenFit, aspect: f32) -> Self {
        let scale = fit.view_scale(aspect);
        let projection = match self.projection {
            Projection::Orthographic { view_height } => Projection::Orthographic {
                view_height: view_height * scale,
            },
            Projection::Perspective { vertical_fov } => Projection::Perspective {
                vertical_fov: 2.0 * ((vertical_fov / 2.0).tan() * scale).atan(),
            },
            Projection::Parallel {
                view_height,
                oblique_angle,
                oblique_depth,
            } => Projection::Parallel {
                view_height: view_height * scale,
                oblique_angle,
                oblique_depth,
            },
        };
        Self { projection, ..self }
    }

    /// Where light is seen from to shade what this camera shows: the
    /// camera itself in perspective; far behind it in parallel views,
    /// which see what is behind them too, so every point is seen from the
    /// same side, as all of them are seen along the same direction.
    #[must_use]
    pub(crate) fn lighting_position(&self) -> Vec3 {
        match self.projection {
            Projection::Parallel { .. } => match (self.target - self.position).normalized() {
                Some(forward) => self.position - forward * FAR_PLANE,
                None => self.position,
            },
            Projection::Orthographic { .. } | Projection::Perspective { .. } => self.position,
        }
    }

    /// Matrix that takes world coordinates to the screen.
    ///
    /// Returns `None` if `position` equals `target` or the camera looks
    /// straight up or down, since its orientation would be undefined.
    #[must_use]
    pub fn view_projection(&self, aspect_ratio: f32) -> Option<Mat4> {
        let view = Mat4::look_at(self.position, self.target, Vec3::UP)?;
        Some(self.projection_matrix(aspect_ratio, FAR_PLANE) * view)
    }

    /// As [`Camera::view_projection`], showing only what is closer than
    /// `distance` (and than the farthest the camera draws).
    #[must_use]
    pub(crate) fn view_projection_within(&self, aspect_ratio: f32, distance: f32) -> Option<Mat4> {
        let view = Mat4::look_at(self.position, self.target, Vec3::UP)?;
        Some(self.projection_matrix(aspect_ratio, distance.min(FAR_PLANE)) * view)
    }

    /// The point of the `z = 0` plane seen at `pixel` of a window of size
    /// `window` (physical pixels from its top-left corner, Y downwards), for
    /// a 2D camera: orthographic and looking straight along -Z, as
    /// [`Camera::new_2d`] makes them. `None` for perspective cameras and
    /// empty windows.
    #[must_use]
    // Pixel dimensions are far below 2^24, so converting them to `f32` is exact.
    #[allow(clippy::cast_precision_loss)]
    pub fn screen_to_world_2d(&self, pixel: Vec2, window: WindowSize) -> Option<Vec2> {
        self.area_to_world_2d(
            pixel,
            ScreenArea::whole(window.width as f32, window.height as f32),
        )
    }

    /// As [`Camera::screen_to_world_2d`], for a game adapted to `window`
    /// as `fit` says: the camera [`fitted`](Self::fitted) to it, seen in
    /// the part of it the game is shown in.
    #[must_use]
    // Pixel dimensions are far below 2^24, so converting them to `f32` is exact.
    #[allow(clippy::cast_precision_loss)]
    pub fn fitted_screen_to_world_2d(
        &self,
        pixel: Vec2,
        window: WindowSize,
        fit: ScreenFit,
    ) -> Option<Vec2> {
        let area = fit.shown_area(window.width as f32, window.height as f32);
        let seen = self.fitted(fit, area.aspect_ratio()?);
        seen.area_to_world_2d(pixel, area)
    }

    /// The point of the `z = 0` plane seen at `pixel` of a screen whose
    /// part `area` shows this camera's view.
    fn area_to_world_2d(&self, pixel: Vec2, area: ScreenArea) -> Option<Vec2> {
        let Projection::Orthographic { view_height } = self.projection else {
            return None;
        };
        area.aspect_ratio()?;
        let units_per_pixel = view_height / area.height;
        let center = Vec2::new(area.x + area.width / 2.0, area.y + area.height / 2.0);
        Some(Vec2::new(
            self.position.x + (pixel.x - center.x) * units_per_pixel,
            self.position.y - (pixel.y - center.y) * units_per_pixel,
        ))
    }

    fn projection_matrix(&self, aspect_ratio: f32, far: f32) -> Mat4 {
        match self.projection {
            Projection::Orthographic { view_height } => {
                let half_height = view_height / 2.0;
                let half_width = half_height * aspect_ratio;
                Mat4::orthographic(
                    -half_width,
                    half_width,
                    -half_height,
                    half_height,
                    NEAR_PLANE,
                    far,
                )
            }
            Projection::Perspective { vertical_fov } => {
                Mat4::perspective(vertical_fov, aspect_ratio, NEAR_PLANE, far)
            }
            Projection::Parallel {
                view_height,
                oblique_angle,
                oblique_depth,
            } => {
                let half_height = view_height / 2.0;
                let half_width = half_height * aspect_ratio;
                let flat = Mat4::orthographic(
                    -half_width,
                    half_width,
                    -half_height,
                    half_height,
                    -far,
                    far,
                );
                flat * depth_shear(oblique_angle, oblique_depth)
            }
        }
    }
}

/// Moves what the camera sees by `depth` world units towards `angle` on
/// the screen for each unit it is farther than the camera (in front of the
/// camera, depth grows along the view's -z).
fn depth_shear(angle: f32, depth: f32) -> Mat4 {
    let (sin, cos) = angle.sin_cos();
    Mat4::from_columns([
        [1.0, 0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [-depth * cos, -depth * sin, 1.0, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ])
}

impl Default for Camera {
    fn default() -> Self {
        Self::new_2d(DEFAULT_2D_VIEW_HEIGHT)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::screen_fit::FitMode;

    #[test]
    fn cameras_follow_the_place_they_are_given() {
        let flat = Camera::centered_2d(Vec2::new(3.0, -1.0), 5.0);
        let turned = Mat4::from_translation(Vec3::new(1.0, 2.0, 3.0))
            * Mat4::from_rotation_y(std::f32::consts::FRAC_PI_2);
        let solid = Camera::along_transform(turned, Projection::Perspective { vertical_fov: 0.5 });

        assert_eq!(flat.target, Vec3::new(3.0, -1.0, 0.0));
        assert_eq!(
            flat.projection,
            Projection::Orthographic { view_height: 5.0 }
        );
        // A quarter turn about +Y points -Z (forward) to -X.
        assert!((solid.target - Vec3::new(0.0, 2.0, 3.0)).length() < 1e-5);
        assert_eq!(
            solid.projection,
            Projection::Perspective { vertical_fov: 0.5 }
        );
    }

    #[test]
    fn cameras_move_across_what_they_see() {
        let offset = Vec2::new(2.0, 0.5);
        let flat = Camera::centered_2d(Vec2::new(3.0, -1.0), 5.0).moved_across(offset);
        // Seen from +X, the right is -Z.
        let side = Camera::new_3d(Vec3::new(4.0, 0.0, 0.0), Vec3::ZERO).moved_across(offset);
        let down = Camera::new_3d(Vec3::UP, Vec3::ZERO);

        assert!((flat.target - Vec3::new(5.0, -0.5, 0.0)).length() < EPSILON);
        assert!((side.position - Vec3::new(4.0, 0.5, -2.0)).length() < EPSILON);
        assert!((side.target - Vec3::new(0.0, 0.5, -2.0)).length() < EPSILON);
        assert_eq!(down.moved_across(offset), down);
    }

    const EPSILON: f32 = 1e-5;

    #[test]
    fn camera_2d_maps_view_height_to_screen_edges() {
        let matrix = Camera::new_2d(4.0)
            .view_projection(1.0)
            .expect("valid camera");

        let top = matrix.transform_point(Vec3::new(0.0, 2.0, 0.0));

        assert!((top.y - 1.0).abs() < EPSILON);
    }

    #[test]
    fn fitted_cameras_show_the_game_s_width_on_taller_screens() {
        let fit = ScreenFit::new(FitMode::KeepWidth, (16, 9));
        let flat = Camera::new_2d(9.0).fitted(fit, 4.0 / 3.0);
        let solid = Camera::new_3d(Vec3::new(0.0, 0.0, 5.0), Vec3::ZERO).fitted(fit, 4.0 / 3.0);

        let Projection::Orthographic { view_height } = flat.projection else {
            panic!("a 2D camera stays orthographic");
        };
        assert!((view_height - 12.0).abs() < 1e-5);
        let Projection::Perspective { vertical_fov } = solid.projection else {
            panic!("a 3D camera stays perspective");
        };
        let wide_width = (DEFAULT_VERTICAL_FOV / 2.0).tan() * 16.0 / 9.0;
        assert!(((vertical_fov / 2.0).tan() * 4.0 / 3.0 - wide_width).abs() < 1e-5);
        assert_eq!(
            Camera::new_2d(9.0).fitted(ScreenFit::default(), 4.0 / 3.0),
            Camera::new_2d(9.0)
        );
    }

    #[test]
    fn points_in_a_game_with_bars_are_found_in_the_part_it_is_shown_in() {
        let camera = Camera::new_2d(2.0);
        let window = WindowSize::new(400, 100);
        let bars = ScreenFit::new(FitMode::Bars, (1, 1));

        let corner = camera.fitted_screen_to_world_2d(Vec2::new(150.0, 0.0), window, bars);
        let center = camera.fitted_screen_to_world_2d(Vec2::new(200.0, 50.0), window, bars);

        assert_eq!(corner, Some(Vec2::new(-1.0, 1.0)));
        assert_eq!(center, Some(Vec2::ZERO));
        assert_eq!(
            camera.fitted_screen_to_world_2d(Vec2::ZERO, WindowSize::new(0, 10), bars),
            None
        );
    }

    #[test]
    fn camera_2d_widens_view_with_aspect_ratio() {
        let matrix = Camera::new_2d(2.0)
            .view_projection(2.0)
            .expect("valid camera");

        let right_edge = matrix.transform_point(Vec3::new(2.0, 0.0, 0.0));

        assert!((right_edge.x - 1.0).abs() < EPSILON);
    }

    #[test]
    fn camera_3d_shows_target_at_screen_center() {
        let camera = Camera::new_3d(Vec3::new(1.0, 2.0, 3.0), Vec3::ZERO);
        let matrix = camera.view_projection(1.5).expect("valid camera");

        let center = matrix.transform_point(Vec3::ZERO);

        assert!(center.x.abs() < EPSILON && center.y.abs() < EPSILON);
    }

    #[test]
    fn screen_points_are_found_in_the_2d_world() {
        let mut camera = Camera::new_2d(2.0);
        camera.position.x = 5.0;
        camera.target.x = 5.0;
        let window = WindowSize::new(200, 100);

        let center = camera.screen_to_world_2d(Vec2::new(100.0, 50.0), window);
        let top_left = camera.screen_to_world_2d(Vec2::ZERO, window);

        assert_eq!(center, Some(Vec2::new(5.0, 0.0)));
        assert_eq!(top_left, Some(Vec2::new(3.0, 1.0)));
    }

    #[test]
    fn only_2d_cameras_on_a_window_find_screen_points() {
        let perspective = Camera::new_3d(Vec3::new(0.0, 0.0, 5.0), Vec3::ZERO);
        let flat = Camera::new_2d(2.0);

        assert_eq!(
            perspective.screen_to_world_2d(Vec2::ZERO, WindowSize::new(10, 10)),
            None
        );
        assert_eq!(
            flat.screen_to_world_2d(Vec2::ZERO, WindowSize::new(10, 0)),
            None
        );
    }

    fn parallel(oblique_angle: f32, oblique_depth: f32) -> Camera {
        Camera {
            position: Vec3::new(0.0, 0.0, 5.0),
            target: Vec3::new(0.0, 0.0, 4.0),
            projection: Projection::Parallel {
                view_height: 4.0,
                oblique_angle,
                oblique_depth,
            },
        }
    }

    #[test]
    fn parallel_cameras_see_behind_them_too_without_shrinking_things() {
        let matrix = parallel(0.0, 0.0).view_projection(1.0).unwrap();

        let ahead = matrix.transform_point(Vec3::new(0.0, 2.0, -100.0));
        let behind = matrix.transform_point(Vec3::new(0.0, 2.0, 100.0));

        assert!((ahead.y - 1.0).abs() < EPSILON);
        assert!((behind.y - 1.0).abs() < EPSILON);
        assert!(behind.z >= 0.0 && behind.z < ahead.z && ahead.z <= 1.0);
    }

    #[test]
    fn oblique_cameras_draw_farther_things_moved_along_their_angle() {
        let cavalier = parallel(std::f32::consts::FRAC_PI_2, 1.0)
            .view_projection(1.0)
            .unwrap();

        let level = cavalier.transform_point(Vec3::new(0.0, 0.0, 5.0));
        // One unit farther, drawn one unit (half the screen) higher.
        let farther = cavalier.transform_point(Vec3::new(0.0, 0.0, 4.0));

        assert!(level.x.abs() < EPSILON && level.y.abs() < EPSILON);
        assert!(farther.x.abs() < EPSILON && (farther.y - 0.5).abs() < EPSILON);
    }

    #[test]
    fn parallel_cameras_are_fitted_and_shade_from_far_behind() {
        let fit = ScreenFit::new(FitMode::KeepWidth, (16, 9));
        let shown = parallel(0.5, 0.5).fitted(fit, 4.0 / 3.0);

        let Projection::Parallel { view_height, .. } = shown.projection else {
            panic!("a parallel camera stays parallel");
        };
        assert!((view_height - 4.0 * 4.0 / 3.0).abs() < EPSILON);
        assert!(shown.lighting_position().z > 500.0);
        let eye = Camera::new_3d(Vec3::ONE, Vec3::ZERO);
        assert_eq!(eye.lighting_position(), Vec3::ONE);
    }

    #[test]
    fn camera_at_its_target_has_no_view() {
        let camera = Camera::new_3d(Vec3::ZERO, Vec3::ZERO);

        assert!(camera.view_projection(1.0).is_none());
    }
}
