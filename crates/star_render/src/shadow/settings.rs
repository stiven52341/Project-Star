//! The project's shadow settings, which every light follows unless it sets
//! its own (decision 100).

use star_core::{EngineError, EngineResult};

use super::ShadowResolution;
use crate::Light;

/// How far from the camera the sun's shadow reaches, in world units, when
/// the project does not say: beyond it, nothing is shadowed by the sun.
pub const DEFAULT_SUN_SHADOW_DISTANCE: f32 = 50.0;

/// The shadow a light asks for: each part either follows the project's
/// [`ShadowSettings`] (`None`) or is the light's own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct LightShadow {
    /// Whether the light casts a shadow; `None` follows the project.
    pub casts: Option<bool>,
    /// How sharp its shadow is; `None` follows the project.
    pub resolution: Option<ShadowResolution>,
}

impl LightShadow {
    /// Follows the project in everything.
    pub const PROJECT: Self = Self {
        casts: None,
        resolution: None,
    };

    /// Casts no shadow, whatever the project says.
    pub const NONE: Self = Self {
        casts: Some(false),
        resolution: None,
    };

    /// Casts a shadow of `resolution`, whatever the project says.
    #[must_use]
    pub const fn of(resolution: ShadowResolution) -> Self {
        Self {
            casts: Some(true),
            resolution: Some(resolution),
        }
    }
}

/// The shadows of a game: which kinds of lights cast one and how sharp,
/// for the lights that follow the project, and limits for all of them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShadowSettings {
    directional: bool,
    point: bool,
    spot: bool,
    resolution: ShadowResolution,
    max_resolution: ShadowResolution,
    sun_distance: f32,
}

impl Default for ShadowSettings {
    /// No light casts a shadow unless it says so, as before projects had
    /// shadow settings; maps of [`ShadowResolution::default`], no sharper
    /// than the GPU allows.
    fn default() -> Self {
        Self {
            directional: false,
            point: false,
            spot: false,
            resolution: ShadowResolution::default(),
            max_resolution: ShadowResolution::Ultra,
            sun_distance: DEFAULT_SUN_SHADOW_DISTANCE,
        }
    }
}

impl ShadowSettings {
    /// Whether directional lights that follow the project cast a shadow.
    #[must_use]
    pub const fn with_directional(mut self, casts: bool) -> Self {
        self.directional = casts;
        self
    }

    /// Whether point lights that follow the project cast a shadow.
    #[must_use]
    pub const fn with_point(mut self, casts: bool) -> Self {
        self.point = casts;
        self
    }

    /// Whether spot lights that follow the project cast a shadow.
    #[must_use]
    pub const fn with_spot(mut self, casts: bool) -> Self {
        self.spot = casts;
        self
    }

    /// How sharp the shadows of lights that follow the project are.
    #[must_use]
    pub const fn with_resolution(mut self, resolution: ShadowResolution) -> Self {
        self.resolution = resolution;
        self
    }

    /// The sharpest shadows any light casts: lights that ask for sharper
    /// ones get these, so weaker devices can be spared their cost.
    #[must_use]
    pub const fn with_max_resolution(mut self, resolution: ShadowResolution) -> Self {
        self.max_resolution = resolution;
        self
    }

    /// How far from the camera the sun's shadow reaches, in world units:
    /// farther covers more of the world with blurrier shadows.
    ///
    /// # Errors
    ///
    /// Returns [`EngineError::Rendering`] if `distance` is not a positive
    /// number.
    pub fn with_sun_distance(mut self, distance: f32) -> EngineResult<Self> {
        if !(distance.is_finite() && distance > 0.0) {
            return Err(EngineError::Rendering(format!(
                "the sun's shadow reaches a positive distance, not {distance}"
            )));
        }
        self.sun_distance = distance;
        Ok(self)
    }

    /// Whether directional lights that follow the project cast a shadow.
    #[must_use]
    pub const fn directional(&self) -> bool {
        self.directional
    }

    /// Whether point lights that follow the project cast a shadow.
    #[must_use]
    pub const fn point(&self) -> bool {
        self.point
    }

    /// Whether spot lights that follow the project cast a shadow.
    #[must_use]
    pub const fn spot(&self) -> bool {
        self.spot
    }

    /// How sharp the shadows of lights that follow the project are.
    #[must_use]
    pub const fn resolution(&self) -> ShadowResolution {
        self.resolution
    }

    /// The sharpest shadows any light casts.
    #[must_use]
    pub const fn max_resolution(&self) -> ShadowResolution {
        self.max_resolution
    }

    /// How far from the camera the sun's shadow reaches, in world units.
    #[must_use]
    pub const fn sun_distance(&self) -> f32 {
        self.sun_distance
    }

    /// The shadow `light` casts with these settings, if it casts one: its
    /// own choices win over the project's. The resolution is not limited
    /// here; maps are made no bigger than the limit when they are drawn.
    #[must_use]
    pub fn shadow_of(&self, light: &Light) -> Option<ShadowResolution> {
        let (follows, own) = match light {
            Light::Directional(sun) => (self.directional, sun.shadow),
            Light::Point(lamp) => (self.point, lamp.shadow),
            Light::Spot(spot) => (self.spot, spot.shadow),
        };
        own.casts
            .unwrap_or(follows)
            .then(|| own.resolution.unwrap_or(self.resolution))
    }
}

#[cfg(test)]
mod tests {
    use star_math::Vec3;

    use super::*;
    use crate::{Color, DirectionalLight, PointLight, SpotLight};

    fn sun(shadow: LightShadow) -> Light {
        DirectionalLight {
            direction: Vec3::new(0.0, -1.0, 0.0),
            color: Color::WHITE,
            intensity: 1.0,
            shadow,
        }
        .into()
    }

    fn lamp(shadow: LightShadow) -> Light {
        PointLight {
            position: Vec3::ZERO,
            color: Color::WHITE,
            intensity: 1.0,
            range: 5.0,
            shadow,
        }
        .into()
    }

    fn spot(shadow: LightShadow) -> Light {
        SpotLight {
            position: Vec3::ZERO,
            direction: Vec3::new(0.0, -1.0, 0.0),
            color: Color::WHITE,
            intensity: 1.0,
            range: 5.0,
            angle: 0.5,
            blend: 0.2,
            shadow,
        }
        .into()
    }

    #[test]
    fn by_default_only_lights_that_ask_cast_a_shadow() {
        let settings = ShadowSettings::default();

        assert_eq!(settings.shadow_of(&sun(LightShadow::PROJECT)), None);
        assert_eq!(settings.shadow_of(&lamp(LightShadow::NONE)), None);
        assert_eq!(
            settings.shadow_of(&spot(LightShadow::of(ShadowResolution::High))),
            Some(ShadowResolution::High)
        );
    }

    #[test]
    fn lights_that_follow_the_project_cast_as_their_kind_says() {
        let settings = ShadowSettings::default()
            .with_directional(true)
            .with_spot(true)
            .with_resolution(ShadowResolution::Low);

        assert_eq!(
            settings.shadow_of(&sun(LightShadow::PROJECT)),
            Some(ShadowResolution::Low)
        );
        assert_eq!(
            settings.shadow_of(&spot(LightShadow::PROJECT)),
            Some(ShadowResolution::Low)
        );
        assert_eq!(settings.shadow_of(&lamp(LightShadow::PROJECT)), None);
    }

    #[test]
    fn a_light_s_own_choices_win_one_by_one() {
        let settings = ShadowSettings::default()
            .with_point(true)
            .with_resolution(ShadowResolution::Low);
        let own_resolution = LightShadow {
            casts: None,
            resolution: Some(ShadowResolution::Ultra),
        };
        let own_casting = LightShadow {
            casts: Some(true),
            resolution: None,
        };

        assert_eq!(settings.shadow_of(&lamp(LightShadow::NONE)), None);
        assert_eq!(
            settings.shadow_of(&lamp(own_resolution)),
            Some(ShadowResolution::Ultra)
        );
        assert_eq!(
            settings.shadow_of(&sun(own_casting)),
            Some(ShadowResolution::Low)
        );
        assert_eq!(settings.shadow_of(&sun(own_resolution)), None);
    }

    #[test]
    fn the_sun_s_shadow_reaches_a_positive_distance() {
        let settings = ShadowSettings::default();

        assert_eq!(settings.sun_distance(), DEFAULT_SUN_SHADOW_DISTANCE);
        assert_eq!(
            settings.with_sun_distance(120.0).unwrap().sun_distance(),
            120.0
        );
        for wrong in [0.0, -5.0, f32::NAN, f32::INFINITY] {
            assert!(settings.with_sun_distance(wrong).is_err(), "{wrong}");
        }
    }
}
