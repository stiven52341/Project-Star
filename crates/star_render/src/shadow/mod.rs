//! Shadows of 3D lights: which lights cast one in a frame, and the views
//! of the world they are drawn from (decision 95).

mod gpu;
mod point;
mod settings;
mod spot;
mod sun;

use star_math::Vec3;

pub(crate) use gpu::{SHADOWS_SIZE, encode_shadows};
pub use point::MAX_POINT_SHADOWS;
pub(crate) use point::{CUBE_FACES, PointShadow};
pub use settings::{DEFAULT_SUN_SHADOW_DISTANCE, LightShadow, ShadowSettings};
pub(crate) use spot::SpotShadow;
pub(crate) use sun::SunShadow;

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

    /// The resolution whose maps are `texels` wide; `None` if none is.
    #[must_use]
    pub fn from_texels(texels: u32) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|resolution| resolution.texels() == texels)
    }
}

/// The most spot lights that cast a shadow in one frame: the first ones
/// that ask for it; later ones light without a shadow.
pub const MAX_SPOT_SHADOWS: usize = 4;

/// What is nearer to a spot or a lamp than this share of its range casts
/// no shadow: depth is kept precise over the rest.
const NEAR_SHARE: f32 = 0.01;

/// The first `LIMIT` lights of `lights` that cast a shadow, by their
/// position among them, as `casts` gives them (with the resolution they
/// ask for), and how many texels wide their maps are: the most any of
/// them asks for, and at most `max_texels`; 0 if none casts one.
fn casters<T, const LIMIT: usize>(
    lights: &[Light],
    casts: impl Fn(&Light) -> Option<(T, ShadowResolution)>,
    max_texels: u32,
) -> ([Option<(usize, T)>; LIMIT], u32) {
    let mut texels = 0;
    let casting = lights
        .iter()
        .take(MAX_LIGHTS)
        .enumerate()
        .filter_map(|(index, light)| {
            let (caster, resolution) = casts(light)?;
            texels = texels.max(resolution.texels());
            Some((index, caster))
        })
        .take(LIMIT);
    let casting = packed(casting);
    (casting, texels.min(max_texels))
}

/// The first `LIMIT` of `items`, one after the other from the first.
fn packed<T, const LIMIT: usize>(items: impl Iterator<Item = T>) -> [Option<T>; LIMIT] {
    let mut slots = [const { None }; LIMIT];
    for (slot, item) in slots.iter_mut().zip(items) {
        *slot = Some(item);
    }
    slots
}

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
    /// One after the other from the first: the rest are `None`.
    pub(crate) points: [Option<PointShadow>; MAX_POINT_SHADOWS],
    /// How many texels wide each face of a point light's cube is.
    pub(crate) point_texels: u32,
}

impl FrameShadows {
    /// The shadows `lights` cast with `settings`, seen by `camera` on a
    /// target of `aspect_ratio`, with maps of at most `max_texels` (the
    /// GPU's largest texture, or the settings' limit if it is smaller).
    #[must_use]
    pub(crate) fn of(
        lights: &[Light],
        settings: &ShadowSettings,
        camera: &Camera,
        aspect_ratio: f32,
        max_texels: u32,
    ) -> Self {
        let (spots, spot_texels) = spot::spot_shadows(lights, settings, max_texels);
        let (points, point_texels) = point::point_shadows(lights, settings, max_texels);
        Self {
            sun: sun::sun_shadow(lights, settings, camera, aspect_ratio, max_texels),
            spots,
            spot_texels,
            points,
            point_texels,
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

    /// The point lights that cast a shadow, in the order of their cubes.
    pub(crate) fn points(&self) -> impl Iterator<Item = &PointShadow> {
        self.points.iter().flatten()
    }

    /// Which cube of the point lights' maps holds the shadow of the light
    /// in position `light` of the frame, if it casts one: its faces are
    /// the [`CUBE_FACES`] layers from `cube * CUBE_FACES`.
    #[must_use]
    pub(crate) fn point_cube(&self, light: usize) -> Option<usize> {
        self.points().position(|shadow| shadow.light == light)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Color, DEFAULT_SPOT_ANGLE, DEFAULT_SPOT_BLEND, DirectionalLight, PointLight, SpotLight,
    };

    #[test]
    fn resolutions_are_found_by_their_texels() {
        for resolution in ShadowResolution::ALL {
            assert_eq!(
                ShadowResolution::from_texels(resolution.texels()),
                Some(resolution)
            );
        }
        assert_eq!(ShadowResolution::from_texels(1000), None);
    }

    #[test]
    fn resolutions_grow_from_the_lowest() {
        let texels = ShadowResolution::ALL.map(ShadowResolution::texels);

        assert_eq!(texels, [512, 1024, 2048, 4096]);
        assert_eq!(ShadowResolution::default(), ShadowResolution::Medium);
    }

    #[test]
    fn frames_gather_the_shadows_of_every_kind_of_light() {
        let spot = SpotLight {
            position: Vec3::new(0.0, 3.0, 0.0),
            direction: Vec3::new(0.0, -1.0, 0.0),
            color: Color::WHITE,
            intensity: 1.0,
            range: 5.0,
            angle: DEFAULT_SPOT_ANGLE,
            blend: DEFAULT_SPOT_BLEND,
            shadow: LightShadow::of(ShadowResolution::Low),
        };
        let sun = DirectionalLight {
            direction: Vec3::new(1.0, -1.0, 0.0),
            color: Color::WHITE,
            intensity: 1.0,
            shadow: LightShadow::of(ShadowResolution::High),
        };
        let lamp = PointLight {
            position: Vec3::new(0.0, 3.0, 0.0),
            color: Color::WHITE,
            intensity: 1.0,
            range: 5.0,
            shadow: LightShadow::of(ShadowResolution::Medium),
        };
        let lights = [
            spot.into(),
            sun.into(),
            lamp.into(),
            SpotLight {
                shadow: LightShadow::NONE,
                ..spot
            }
            .into(),
            spot.into(),
        ];
        let camera = Camera::new_3d(Vec3::new(0.0, 4.0, 4.0), Vec3::ZERO);

        let shadows = FrameShadows::of(&lights, &ShadowSettings::default(), &camera, 1.0, 8192);

        assert_eq!(shadows.sun.unwrap().light, 1);
        assert_eq!(shadows.spot_layer(0), Some(0));
        assert_eq!(shadows.spot_layer(3), None);
        assert_eq!(shadows.spot_layer(4), Some(1));
        assert_eq!(shadows.spot_texels, 512);
        assert_eq!(shadows.point_cube(2), Some(0));
        assert_eq!(shadows.point_cube(0), None);
        assert_eq!(shadows.point_texels, 1024);
        assert_eq!(
            FrameShadows::of(&[], &ShadowSettings::default(), &camera, 1.0, 8192),
            FrameShadows::default()
        );
    }
}
