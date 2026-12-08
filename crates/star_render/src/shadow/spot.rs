//! The shadows of spot lights: each one drawn with perspective from its
//! spot, over its cone and up to its range, into one layer of the spots'
//! maps. Every layer has the size the sharpest of them asks for.

use std::f32::consts::PI;

use star_math::Mat4;

use super::{MAX_SPOT_SHADOWS, up_for};
use crate::{Light, MAX_LIGHTS, MAX_SPOT_ANGLE, SpotLight};

/// The map sees a little wider than the cone, so the filtering at its edge
/// still reads inside the map.
const MARGIN: f32 = 1.1;
/// The widest a spot's map sees, in radians: a perspective of half a turn
/// would see nothing.
const WIDEST_VIEW: f32 = PI * 0.95;
/// What is nearer to the spot than this share of its range casts no
/// shadow: depth is kept precise over the rest.
const NEAR_SHARE: f32 = 0.01;

/// A spot light that casts a shadow in a frame, and how it is drawn.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct SpotShadow {
    /// The spot's position among the frame's lights.
    pub(crate) light: usize,
    /// From the world to its layer of the maps: x and y across it, z its
    /// depth.
    pub(crate) view_projection: Mat4,
    /// How wide one texel of its map is one world unit away from the spot:
    /// texels grow with the distance.
    pub(crate) spread: f32,
}

/// The shadows of the first [`MAX_SPOT_SHADOWS`] spots of `lights` that
/// cast one (and can shine), one after the other, and how many texels wide
/// their maps are: the most any of them asks for, and at most
/// `max_texels` (the GPU's largest texture).
#[must_use]
pub(crate) fn spot_shadows(
    lights: &[Light],
    max_texels: u32,
) -> ([Option<SpotShadow>; MAX_SPOT_SHADOWS], u32) {
    let casting = || {
        lights
            .iter()
            .take(MAX_LIGHTS)
            .enumerate()
            .filter_map(|(index, light)| match *light {
                Light::Spot(spot) => Some((index, spot, spot.shadow?)),
                _ => None,
            })
            .take(MAX_SPOT_SHADOWS)
    };
    let texels = casting()
        .map(|(_, _, resolution)| resolution.texels())
        .max()
        .unwrap_or(0)
        .min(max_texels);
    let mut shadows = [None; MAX_SPOT_SHADOWS];
    let fitted = casting().filter_map(|(light, spot, _)| {
        let (view_projection, spread) = fit_spot(&spot, texels)?;
        Some(SpotShadow {
            light,
            view_projection,
            spread,
        })
    });
    for (slot, shadow) in shadows.iter_mut().zip(fitted) {
        *slot = Some(shadow);
    }
    (shadows, texels)
}

/// The view from `spot` over its cone, on a map of `texels`, and how wide
/// one texel is one world unit away; `None` for a spot that cannot shine.
fn fit_spot(spot: &SpotLight, texels: u32) -> Option<(Mat4, f32)> {
    let direction = spot.direction.normalized()?;
    let reaches = spot.range.is_finite() && spot.range > 0.0;
    let is_cone = spot.angle > 0.0 && spot.angle < MAX_SPOT_ANGLE;
    if !reaches || !is_cone || texels == 0 {
        return None;
    }
    let field = (2.0 * spot.angle * MARGIN).min(WIDEST_VIEW);
    let view = Mat4::look_at(spot.position, spot.position + direction, up_for(direction))?;
    let projection = Mat4::perspective(field, 1.0, spot.range * NEAR_SHARE, spot.range);
    // Texel counts are far below where `f32` skips whole numbers.
    #[allow(clippy::cast_precision_loss)]
    let spread = 2.0 * (field / 2.0).tan() / texels as f32;
    let fitted = projection * view;
    fitted
        .to_columns()
        .as_flattened()
        .iter()
        .chain([spread].iter())
        .all(|value| value.is_finite())
        .then_some((fitted, spread))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Color, DEFAULT_SPOT_ANGLE, DEFAULT_SPOT_BLEND, ShadowResolution};
    use star_math::Vec3;

    const PLENTY: u32 = 8192;

    fn spot(shadow: Option<ShadowResolution>) -> SpotLight {
        SpotLight {
            position: Vec3::new(0.0, 4.0, 0.0),
            direction: Vec3::new(0.0, -1.0, 0.0),
            color: Color::WHITE,
            intensity: 1.0,
            range: 10.0,
            angle: DEFAULT_SPOT_ANGLE,
            blend: DEFAULT_SPOT_BLEND,
            shadow,
        }
    }

    fn lights(spots: &[SpotLight]) -> Vec<Light> {
        spots.iter().map(|&spot| spot.into()).collect()
    }

    #[test]
    fn spots_with_a_shadow_cast_one_in_order() {
        let mut broken = spot(Some(ShadowResolution::Ultra));
        broken.range = 0.0;
        let lights = lights(&[
            spot(None),
            spot(Some(ShadowResolution::Low)),
            broken,
            spot(Some(ShadowResolution::High)),
        ]);

        let (shadows, texels) = spot_shadows(&lights, PLENTY);

        let cast: Vec<usize> = shadows
            .iter()
            .flatten()
            .map(|shadow| shadow.light)
            .collect();
        assert_eq!(cast, [1, 3]);
        assert_eq!(texels, 4096, "the sharpest asked for, even if it fails");
    }

    #[test]
    fn only_the_first_spots_cast_shadows() {
        let lights = lights(&[spot(Some(ShadowResolution::Low)); MAX_SPOT_SHADOWS + 2]);

        let (shadows, _) = spot_shadows(&lights, PLENTY);

        assert!(shadows.iter().all(Option::is_some));
        assert_eq!(
            shadows[MAX_SPOT_SHADOWS - 1].unwrap().light,
            MAX_SPOT_SHADOWS - 1
        );
    }

    #[test]
    fn spot_maps_are_no_bigger_than_the_gpu_allows() {
        let lights = lights(&[spot(Some(ShadowResolution::Ultra))]);

        let (_, texels) = spot_shadows(&lights, 1024);

        assert_eq!(texels, 1024);
    }

    #[test]
    fn without_spots_that_cast_one_there_are_no_spot_shadows() {
        let (shadows, texels) = spot_shadows(&lights(&[spot(None)]), PLENTY);

        assert!(shadows.iter().all(Option::is_none));
        assert_eq!(texels, 0);
    }

    #[test]
    fn the_map_sees_the_cone_up_to_its_range() {
        let lights = lights(&[spot(Some(ShadowResolution::Medium))]);
        let (shadows, _) = spot_shadows(&lights, PLENTY);
        let shadow = shadows[0].unwrap();
        let on_map = |point: Vec3| shadow.view_projection.transform_point(point);

        let below = on_map(Vec3::ZERO);
        let lower = on_map(Vec3::new(0.0, -2.0, 0.0));
        let edge = on_map(Vec3::new(4.0 * DEFAULT_SPOT_ANGLE.tan(), 0.0, 0.0));
        let beyond = on_map(Vec3::new(0.0, -7.0, 0.0));

        assert!(below.x.abs() < 1e-5 && below.y.abs() < 1e-5, "{below:?}");
        assert!(below.z > 0.0 && below.z < lower.z && lower.z < 1.0);
        assert!(edge.x.abs().max(edge.y.abs()) < 1.0, "{edge:?}");
        assert!(beyond.z > 1.0, "past its range");
        let texel = 2.0 * (DEFAULT_SPOT_ANGLE * MARGIN).tan() / 1024.0;
        assert!((shadow.spread - texel).abs() < 1e-7);
    }
}
