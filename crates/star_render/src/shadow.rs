//! Shadows of 3D lights: which light casts one, and the view of the world
//! it is drawn from.
//!
//! The sun's shadow is a shadow map: the depth of what the sun reaches,
//! drawn from the sun into a square texture, and compared with the depth
//! of every lit point. The map covers what the camera sees up to
//! [`SUN_SHADOW_DISTANCE`]; cascades, which spend more texels near the
//! camera, can come on top of it.

use star_math::{Mat4, Vec3};

use crate::{Camera, Light, MAX_LIGHTS};

/// How many texels wide a light's shadow map is: more gives sharper
/// shadows, and costs more memory and drawing time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ShadowResolution {
    /// 512 texels: soft and cheap, for small screens and simple games.
    Low,
    /// 1024 texels.
    #[default]
    Medium,
    /// 2048 texels.
    High,
    /// 4096 texels: the sharpest, for powerful GPUs. GPUs that cannot hold
    /// a texture this big use the biggest they can.
    Ultra,
}

impl ShadowResolution {
    /// Every resolution, from the lowest.
    pub const ALL: [Self; 4] = [Self::Low, Self::Medium, Self::High, Self::Ultra];

    /// How many texels wide (and high) its shadow map is.
    #[must_use]
    pub const fn texels(self) -> u32 {
        match self {
            Self::Low => 512,
            Self::Medium => 1024,
            Self::High => 2048,
            Self::Ultra => 4096,
        }
    }
}

/// How far from the camera the sun's shadow reaches, in world units: the
/// map is spread over what the camera sees up to here.
pub const SUN_SHADOW_DISTANCE: f32 = 50.0;

/// How far beyond what the camera sees, towards the sun, things still cast
/// shadows into the view: a tall tower behind the camera, for example.
const CASTER_REACH: f32 = SUN_SHADOW_DISTANCE;

/// The size of the map is rounded up to steps of this many world units, so
/// rounding errors while the camera turns do not change it (which would
/// make the edges of shadows shimmer).
const SIZE_STEP: f32 = 1.0 / 16.0;

/// Under this, the sun shines (almost) straight up or down, and the view
/// from it turns around another axis.
const PARALLEL: f32 = 1e-4;

/// The sun that casts a shadow in a frame, and how it is drawn.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct SunShadow {
    /// The sun's position among the frame's lights.
    pub(crate) light: usize,
    /// From the world to the shadow map: x and y across it, z its depth.
    pub(crate) view_projection: Mat4,
    /// How many texels wide its map is.
    pub(crate) texels: u32,
    /// How wide one texel of the map is, in world units.
    pub(crate) texel_size: f32,
}

/// The shadow of the first directional light of `lights` that casts one,
/// seen by `camera` on a target of `aspect_ratio`, with a map of at most
/// `max_texels` (the GPU's largest texture). `None` if no light casts a
/// shadow, or the camera or the light have no view.
#[must_use]
pub(crate) fn sun_shadow(
    lights: &[Light],
    camera: &Camera,
    aspect_ratio: f32,
    max_texels: u32,
) -> Option<SunShadow> {
    let (light, direction, resolution) =
        lights
            .iter()
            .take(MAX_LIGHTS)
            .enumerate()
            .find_map(|(index, light)| match light {
                Light::Directional(sun) => Some((index, sun.direction, sun.shadow?)),
                _ => None,
            })?;
    let texels = resolution.texels().min(max_texels);
    let seen = camera.view_projection_within(aspect_ratio, SUN_SHADOW_DISTANCE)?;
    let (view_projection, texel_size) = fit_sun(direction, seen, texels)?;
    Some(SunShadow {
        light,
        view_projection,
        texels,
        texel_size,
    })
}

/// The view from a sun shining along `direction` over what
/// `seen` (a camera's view projection) shows, on a map of `texels`, and
/// the size of one texel in world units.
///
/// The map covers a sphere around the camera's view, so turning the camera
/// does not change its size, and it only moves in whole texels, so the
/// shadows of things that stand still do not shimmer while the camera
/// moves.
fn fit_sun(direction: Vec3, seen: Mat4, texels: u32) -> Option<(Mat4, f32)> {
    let direction = direction.normalized()?;
    let corners = view_corners(seen)?;
    let center = corners.iter().fold(Vec3::ZERO, |sum, &corner| sum + corner) * (1.0 / CORNERS);
    let farthest = corners
        .iter()
        .map(|&corner| (corner - center).length())
        .fold(0.0, f32::max);
    let radius = (farthest / SIZE_STEP).ceil() * SIZE_STEP;
    let up = if direction.cross(Vec3::UP).length() < PARALLEL {
        Vec3::new(0.0, 0.0, -1.0)
    } else {
        Vec3::UP
    };
    let view = Mat4::look_at(Vec3::ZERO, direction, up)?;
    // Texel counts are far below where `f32` skips whole numbers.
    #[allow(clippy::cast_precision_loss)]
    let texel_size = 2.0 * radius / texels as f32;
    let middle = view.transform_point(center);
    let snap = |value: f32| (value / texel_size).floor() * texel_size;
    let (x, y) = (snap(middle.x), snap(middle.y));
    // The view looks along its -z: what is in front has a negative z.
    let depth = -middle.z;
    let projection = Mat4::orthographic(
        x - radius,
        x + radius,
        y - radius,
        y + radius,
        depth - radius - CASTER_REACH,
        depth + radius,
    );
    let fitted = projection * view;
    fitted
        .to_columns()
        .as_flattened()
        .iter()
        .all(|value| value.is_finite())
        .then_some((fitted, texel_size))
}

/// How many corners a view has.
const CORNERS: f32 = 8.0;

/// The eight corners of what the view projection `seen` shows, in the
/// world: the near ones, then the far ones.
fn view_corners(seen: Mat4) -> Option<[Vec3; 8]> {
    let inverse = seen.inverse()?;
    let mut corners = [Vec3::ZERO; 8];
    let mut index = 0;
    for depth in [0.0, 1.0] {
        for y in [-1.0, 1.0] {
            for x in [-1.0, 1.0] {
                corners[index] = inverse.transform_point(Vec3::new(x, y, depth));
                index += 1;
            }
        }
    }
    Some(corners)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Color, DirectionalLight, PointLight};

    const SQUARE: f32 = 1.0;
    const PLENTY: u32 = 8192;

    fn sun(direction: Vec3, shadow: Option<ShadowResolution>) -> Light {
        DirectionalLight {
            direction,
            color: Color::WHITE,
            intensity: 1.0,
            shadow,
        }
        .into()
    }

    fn camera() -> Camera {
        Camera::new_3d(Vec3::new(0.0, 4.0, 4.0), Vec3::ZERO)
    }

    const SLANTED: Vec3 = Vec3::new(1.0, -1.0, 0.0);

    #[test]
    fn resolutions_grow_from_the_lowest() {
        let texels = ShadowResolution::ALL.map(ShadowResolution::texels);

        assert_eq!(texels, [512, 1024, 2048, 4096]);
        assert_eq!(ShadowResolution::default(), ShadowResolution::Medium);
    }

    #[test]
    fn the_first_sun_with_a_shadow_casts_it() {
        let lamp = PointLight {
            position: Vec3::ZERO,
            color: Color::WHITE,
            intensity: 1.0,
            range: 2.0,
        };
        let lights = [
            lamp.into(),
            sun(SLANTED, None),
            sun(SLANTED, Some(ShadowResolution::High)),
            sun(SLANTED, Some(ShadowResolution::Low)),
        ];

        let shadow = sun_shadow(&lights, &camera(), SQUARE, PLENTY).unwrap();

        assert_eq!(shadow.light, 2);
        assert_eq!(shadow.texels, 2048);
    }

    #[test]
    fn without_a_sun_that_casts_one_there_is_no_shadow() {
        let lights = [sun(SLANTED, None), sun(Vec3::ZERO, None)];

        assert_eq!(sun_shadow(&lights, &camera(), SQUARE, PLENTY), None);
        assert_eq!(
            sun_shadow(
                &[sun(Vec3::ZERO, Some(ShadowResolution::Low))],
                &camera(),
                SQUARE,
                PLENTY
            ),
            None,
            "a sun without direction"
        );
    }

    #[test]
    fn maps_are_no_bigger_than_the_gpu_allows() {
        let lights = [sun(SLANTED, Some(ShadowResolution::Ultra))];

        let shadow = sun_shadow(&lights, &camera(), SQUARE, 2048).unwrap();

        assert_eq!(shadow.texels, 2048);
    }

    /// Where `point` falls on the map: x and y from -1 to 1, depth from 0
    /// to 1.
    fn on_map(shadow: &SunShadow, point: Vec3) -> Vec3 {
        shadow.view_projection.transform_point(point)
    }

    fn inside(point: Vec3) -> bool {
        point.x.abs() <= 1.0 && point.y.abs() <= 1.0 && (0.0..=1.0).contains(&point.z)
    }

    #[test]
    fn the_map_covers_what_the_camera_sees_and_what_shades_it() {
        let shadow = sun_shadow(
            &[sun(SLANTED, Some(ShadowResolution::Medium))],
            &camera(),
            SQUARE,
            PLENTY,
        )
        .unwrap();

        assert!(inside(on_map(&shadow, Vec3::ZERO)));
        let far_in_view = Vec3::new(0.0, -20.0, -20.0);
        assert!(inside(on_map(&shadow, far_in_view)));
        let toward_the_sun = Vec3::new(-10.0, 10.0, 0.0);
        assert!(inside(on_map(&shadow, toward_the_sun)));
        assert!(!inside(on_map(&shadow, Vec3::new(500.0, 0.0, 0.0))));
    }

    #[test]
    fn nearer_to_the_sun_is_less_deep() {
        let shadow = sun_shadow(
            &[sun(SLANTED, Some(ShadowResolution::Medium))],
            &camera(),
            SQUARE,
            PLENTY,
        )
        .unwrap();

        let ground = on_map(&shadow, Vec3::ZERO);
        let above = on_map(&shadow, Vec3::new(-1.0, 1.0, 0.0));

        assert!(above.z < ground.z, "{above:?} {ground:?}");
        assert!((above.x - ground.x).abs() < 1e-4, "both on one sunbeam");
        assert!((above.y - ground.y).abs() < 1e-4, "both on one sunbeam");
    }

    #[test]
    fn suns_straight_down_still_cast_shadows() {
        let shadow = sun_shadow(
            &[sun(Vec3::new(0.0, -1.0, 0.0), Some(ShadowResolution::Low))],
            &camera(),
            SQUARE,
            PLENTY,
        );

        assert!(shadow.is_some());
    }

    #[test]
    fn moving_the_camera_moves_the_map_by_whole_texels() {
        let lights = [sun(SLANTED, Some(ShadowResolution::Low))];
        let at = |offset: f32| {
            let camera = Camera::new_3d(Vec3::new(offset, 4.0, 4.0), Vec3::new(offset, 0.0, 0.0));
            sun_shadow(&lights, &camera, SQUARE, PLENTY).unwrap()
        };
        let (before, after) = (at(0.0), at(0.013));

        assert_eq!(before.texel_size, after.texel_size);
        let texels_moved = |point: Vec3| {
            let shift = on_map(&after, point).x - on_map(&before, point).x;
            f64::from(shift) * f64::from(after.texels) / 2.0
        };
        let moved = texels_moved(Vec3::ZERO);
        assert!((moved - moved.round()).abs() < 1e-2, "{moved}");
    }
}
