//! What a body is: how it moves, its outline and its surface.

use std::f32::consts::FRAC_PI_2;

use star_core::{EngineError, EngineResult};

use crate::{MAX_FLOOR_SLOPE, Shape2d};

/// How a body moves.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum BodyKind {
    /// Moved by the simulation: gravity, collisions, impulses.
    #[default]
    Dynamic,
    /// Never moves: floors, walls.
    Static,
    /// Moved only by its velocity, which the game sets; it pushes dynamic
    /// bodies but nothing pushes it (moving platforms, doors).
    Kinematic,
    /// Moved by the velocity the game sets and by gravity, sliding along
    /// the floors, walls and ceilings it meets instead of bouncing or
    /// tipping over: players, enemies that walk. It climbs low
    /// steps, rides the kinematic bodies it stands on, and pushes dynamic
    /// ones by its mass. Nothing turns it.
    Character,
}

/// Friction of a surface when none is given: things slide a little.
pub const DEFAULT_FRICTION: f32 = 0.5;
/// Mass per square (2D) or cubic (3D) world unit when none is given.
pub const DEFAULT_DENSITY: f32 = 1.0;
/// The highest step a character climbs when none is given, in world units:
/// a stair for a character two units tall.
pub const DEFAULT_STEP_HEIGHT: f32 = 0.3;

/// What a body is: how it moves, its outline and its surface. Where it is
/// is given when it is added to a [`Physics2d`](crate::Physics2d) (with a
/// [`Shape2d`], the default) or a [`Physics3d`](crate::Physics3d) (with a
/// [`Shape3d`](crate::Shape3d)).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BodySettings<Shape = Shape2d> {
    /// How it moves.
    pub kind: BodyKind,
    /// Its outline.
    pub shape: Shape,
    /// How much gravity pulls it: 0 floats, 1 falls normally.
    pub gravity_scale: f32,
    /// Whether collisions never turn it (characters that stay upright).
    pub fixed_rotation: bool,
    /// How hard it is to slide over: 0 is ice.
    pub friction: f32,
    /// How much it bounces: 0 stops, 1 bounces back as fast as it came.
    pub bounciness: f32,
    /// Mass per square (2D) or cubic (3D) world unit (only dynamic bodies
    /// have mass).
    pub density: f32,
    /// Whether it only detects what overlaps it, without colliding:
    /// areas that open doors, pick up coins or hurt.
    pub is_sensor: bool,
    /// The steepest slope a character stands on and climbs, in radians
    /// from level: under a quarter turn. Only characters use it; the others
    /// tell their floors by [`MAX_FLOOR_SLOPE`].
    pub max_slope: f32,
    /// The highest step a character climbs without jumping, in world
    /// units: 0 climbs none. Only characters use it.
    pub step_height: f32,
}

impl<Shape> BodySettings<Shape> {
    /// A body of `kind` and `shape`, pulled by gravity, with the default
    /// surface.
    #[must_use]
    pub const fn new(kind: BodyKind, shape: Shape) -> Self {
        Self {
            kind,
            shape,
            gravity_scale: 1.0,
            fixed_rotation: false,
            friction: DEFAULT_FRICTION,
            bounciness: 0.0,
            density: DEFAULT_DENSITY,
            is_sensor: false,
            max_slope: MAX_FLOOR_SLOPE,
            step_height: DEFAULT_STEP_HEIGHT,
        }
    }

    /// Checks that a [`Physics2d`](crate::Physics2d) or a
    /// [`Physics3d`](crate::Physics3d) can simulate the body.
    ///
    /// # Errors
    ///
    /// [`EngineError::Physics`] if the gravity scale is not a finite
    /// number, the friction, bounciness or step height are negative or not
    /// finite, the steepest slope is not from 0 to under a quarter turn, or
    /// the density is not positive.
    pub fn check(&self) -> EngineResult<()> {
        if !self.gravity_scale.is_finite() {
            return Err(EngineError::Physics(format!(
                "the gravity scale of a body must be a finite number, not {}",
                self.gravity_scale
            )));
        }
        let not_negative = [
            ("friction", self.friction),
            ("bounciness", self.bounciness),
            ("step height", self.step_height),
        ];
        if let Some((what, value)) = not_negative
            .iter()
            .find(|(_, value)| !(value.is_finite() && *value >= 0.0))
        {
            return Err(EngineError::Physics(format!(
                "the {what} of a body cannot be negative: {value}"
            )));
        }
        if !(0.0..FRAC_PI_2).contains(&self.max_slope) {
            return Err(EngineError::Physics(format!(
                "the steepest slope of a character must be from 0 to less than a quarter turn ({FRAC_PI_2} radians), not {}",
                self.max_slope
            )));
        }
        if !(self.density.is_finite() && self.density > 0.0) {
            return Err(EngineError::Physics(format!(
                "the density of a body must be positive, not {}",
                self.density
            )));
        }
        Ok(())
    }
}

/// Checks that each named number (of a body's position or rotation) is
/// finite.
pub(crate) fn check_finite(numbers: &[(&str, f32)]) -> EngineResult<()> {
    match numbers.iter().find(|(_, value)| !value.is_finite()) {
        Some((what, value)) => Err(EngineError::Physics(format!(
            "the {what} of a body must be a finite number, not {value}"
        ))),
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings() -> BodySettings {
        BodySettings::new(BodyKind::Dynamic, Shape2d::circle(1.0).unwrap())
    }

    #[test]
    fn default_settings_can_be_simulated() {
        assert!(settings().check().is_ok());
    }

    #[test]
    fn impossible_surfaces_are_physics_errors() {
        let broken: [fn(&mut BodySettings); 6] = [
            |body| body.max_slope = FRAC_PI_2,
            |body| body.step_height = -0.1,
            |body| body.gravity_scale = f32::NAN,
            |body| body.friction = -1.0,
            |body| body.bounciness = f32::INFINITY,
            |body| body.density = 0.0,
        ];
        for change in broken {
            let mut body = settings();
            change(&mut body);

            assert!(matches!(body.check(), Err(EngineError::Physics(_))));
        }
    }
}
