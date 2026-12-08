//! Shadows of 3D lights: which lights cast one in a frame, and the views
//! of the world they are drawn from (decision 95).

mod gpu;
mod spot;
mod sun;

use star_math::Vec3;

pub(crate) use gpu::{SHADOWS_SIZE, encode_shadows};
pub(crate) use spot::SpotShadow;
pub use sun::SUN_SHADOW_DISTANCE;
pub(crate) use sun::SunShadow;

use crate::{Camera, Light};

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

/// The most spot lights that cast a shadow in one frame: the first ones
/// that ask for it; later ones light without a shadow.
pub const MAX_SPOT_SHADOWS: usize = 4;

/// Under this, a light shines (almost) straight up or down, and the view
/// from it turns around another axis.
const PARALLEL: f32 = 1e-4;

/// Which way is up in the view from a light that shines along `direction`.
fn up_for(direction: Vec3) -> Vec3 {
    if direction.cross(Vec3::UP).length() < PARALLEL {
        Vec3::new(0.0, 0.0, -1.0)
    } else {
        Vec3::UP
    }
}

/// The shadows cast in a frame.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(crate) struct FrameShadows {
    pub(crate) sun: Option<SunShadow>,
    /// One after the other from the first: the rest are `None`.
    pub(crate) spots: [Option<SpotShadow>; MAX_SPOT_SHADOWS],
    /// How many texels wide each spot's map is.
    pub(crate) spot_texels: u32,
}

impl FrameShadows {
    /// The shadows `lights` cast, seen by `camera` on a target of
    /// `aspect_ratio`, with maps of at most `max_texels` (the GPU's largest
    /// texture).
    #[must_use]
    pub(crate) fn of(
        lights: &[Light],
        camera: &Camera,
        aspect_ratio: f32,
        max_texels: u32,
    ) -> Self {
        let (spots, spot_texels) = spot::spot_shadows(lights, max_texels);
        Self {
            sun: sun::sun_shadow(lights, camera, aspect_ratio, max_texels),
            spots,
            spot_texels,
        }
    }

    /// The spots that cast a shadow, in the order of their layers.
    pub(crate) fn spots(&self) -> impl Iterator<Item = &SpotShadow> {
        self.spots.iter().flatten()
    }

    /// The layer of the spots' maps where the light in position `light` of
    /// the frame casts its shadow, if it casts one.
    #[must_use]
    pub(crate) fn spot_layer(&self, light: usize) -> Option<usize> {
        self.spots().position(|shadow| shadow.light == light)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Color, DEFAULT_SPOT_ANGLE, DEFAULT_SPOT_BLEND, DirectionalLight, SpotLight};

    #[test]
    fn resolutions_grow_from_the_lowest() {
        let texels = ShadowResolution::ALL.map(ShadowResolution::texels);

        assert_eq!(texels, [512, 1024, 2048, 4096]);
        assert_eq!(ShadowResolution::default(), ShadowResolution::Medium);
    }

    #[test]
    fn frames_gather_the_shadows_of_suns_and_spots() {
        let spot = SpotLight {
            position: Vec3::new(0.0, 3.0, 0.0),
            direction: Vec3::new(0.0, -1.0, 0.0),
            color: Color::WHITE,
            intensity: 1.0,
            range: 5.0,
            angle: DEFAULT_SPOT_ANGLE,
            blend: DEFAULT_SPOT_BLEND,
            shadow: Some(ShadowResolution::Low),
        };
        let sun = DirectionalLight {
            direction: Vec3::new(1.0, -1.0, 0.0),
            color: Color::WHITE,
            intensity: 1.0,
            shadow: Some(ShadowResolution::High),
        };
        let lights = [
            spot.into(),
            sun.into(),
            SpotLight {
                shadow: None,
                ..spot
            }
            .into(),
            spot.into(),
        ];
        let camera = Camera::new_3d(Vec3::new(0.0, 4.0, 4.0), Vec3::ZERO);

        let shadows = FrameShadows::of(&lights, &camera, 1.0, 8192);

        assert_eq!(shadows.sun.unwrap().light, 1);
        assert_eq!(shadows.spot_layer(0), Some(0));
        assert_eq!(shadows.spot_layer(2), None);
        assert_eq!(shadows.spot_layer(3), Some(1));
        assert_eq!(shadows.spot_texels, 512);
        assert_eq!(
            FrameShadows::of(&[], &camera, 1.0, 8192),
            FrameShadows::default()
        );
    }
}
