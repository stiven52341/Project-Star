//! What a body stands on or leans against: floors, walls and ceilings.

/// The steepest slope a body still stands on, in radians (45 degrees):
/// a surface tilted more is a wall.
pub const MAX_FLOOR_SLOPE: f32 = std::f32::consts::FRAC_PI_4;

/// The kinds of surface a body touches: a floor below it, a wall beside
/// it, a ceiling above it. "Up" is against gravity, or `+y` without
/// gravity. Sensors are never surfaces.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Surfaces {
    /// It stands on something no steeper than [`MAX_FLOOR_SLOPE`].
    pub floor: bool,
    /// Something pushes it sideways.
    pub wall: bool,
    /// Something pushes it down, no steeper than [`MAX_FLOOR_SLOPE`] from
    /// straight down.
    pub ceiling: bool,
}

impl Surfaces {
    /// Adds a surface that pushes the body along a direction whose
    /// cosine with "up" is `upness` (1 straight up, -1 straight down).
    pub(crate) fn add(&mut self, upness: f32) {
        match Surface::facing(upness) {
            Surface::Floor => self.floor = true,
            Surface::Wall => self.wall = true,
            Surface::Ceiling => self.ceiling = true,
        }
    }
}

/// One of the kinds of [`Surfaces`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Surface {
    Floor,
    Wall,
    Ceiling,
}

impl Surface {
    /// The kind of a surface that pushes along a direction whose cosine
    /// with "up" is `upness`.
    pub(crate) fn facing(upness: f32) -> Self {
        let limit = MAX_FLOOR_SLOPE.cos();
        if upness >= limit {
            Self::Floor
        } else if upness <= -limit {
            Self::Ceiling
        } else {
            Self::Wall
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn surfaces(upness: f32) -> Surfaces {
        let mut surfaces = Surfaces::default();
        surfaces.add(upness);
        surfaces
    }

    #[test]
    fn directions_are_floors_walls_or_ceilings() {
        let floor = Surfaces {
            floor: true,
            ..Surfaces::default()
        };
        let wall = Surfaces {
            wall: true,
            ..Surfaces::default()
        };
        let ceiling = Surfaces {
            ceiling: true,
            ..Surfaces::default()
        };
        assert_eq!(surfaces(1.0), floor);
        assert_eq!(surfaces(0.8), floor);
        assert_eq!(surfaces(0.6), wall);
        assert_eq!(surfaces(0.0), wall);
        assert_eq!(surfaces(-0.6), wall);
        assert_eq!(surfaces(-0.8), ceiling);
    }

    #[test]
    fn a_slope_of_45_degrees_is_still_a_floor() {
        assert!(surfaces(MAX_FLOOR_SLOPE.cos()).floor);
    }
}
