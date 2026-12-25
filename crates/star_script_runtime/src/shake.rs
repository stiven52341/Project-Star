//! The shake of cameras (decision 101): it changes what is seen and never
//! moves the camera's node.

use std::cell::Cell;
use std::f64::consts::TAU;

use crate::tasks;

/// How many times a second the view swings to the sides: two swings that do
/// not fit in each other, so the shake does not look like a pendulum.
const SWINGS_ACROSS: [f64; 2] = [9.0, 14.3];
/// How many times a second it swings up and down.
const SWINGS_UP: [f64; 2] = [11.0, 16.7];
/// How much each of the two swings counts; together, 1.
const SWING_PARTS: [f64; 2] = [0.6, 0.4];

/// A shake that fades away, counted with the game's clock.
#[derive(Debug, Clone, Copy)]
struct Shaking {
    strength: f32,
    seconds: f32,
    /// When it began, on the game's clock.
    since: f64,
}

/// The shake of a `Camera2D` or a `Camera3D`, if it has one.
#[derive(Debug, Default)]
pub struct Shake {
    current: Cell<Option<Shaking>>,
}

impl Shake {
    /// A camera that does not shake.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            current: Cell::new(None),
        }
    }

    /// `func shake`: shakes the view up to `strength` world units to each
    /// side, fading away in `seconds`. A shake weaker than what is left of
    /// the one going on changes nothing; without strength or time, it ends
    /// the one going on.
    pub fn start(&self, strength: f32, seconds: f32) {
        let now = tasks::clock();
        let shakes = strength > 0.0 && strength.is_finite() && seconds > 0.0;
        if !shakes {
            self.current.set(None);
        } else if strength >= self.strength_left(now) {
            self.current.set(Some(Shaking {
                strength,
                seconds,
                since: now,
            }));
        }
    }

    /// How far to the right and up the view is moved now, in world units.
    #[must_use]
    pub fn offset(&self) -> [f32; 2] {
        self.offset_at(tasks::clock())
    }

    fn offset_at(&self, now: f64) -> [f32; 2] {
        let Some(shaking) = self.current.get() else {
            return [0.0, 0.0];
        };
        let left = self.strength_left(now);
        [SWINGS_ACROSS, SWINGS_UP].map(|swings| left * swing(swings, now - shaking.since))
    }

    /// How strong the shake going on still is; 0 once it is over.
    // `float` is how StarScript keeps decimals.
    #[allow(clippy::cast_possible_truncation)]
    fn strength_left(&self, now: f64) -> f32 {
        self.current.get().map_or(0.0, |shaking| {
            let passed = (now - shaking.since) / f64::from(shaking.seconds);
            shaking.strength * (1.0 - passed).max(0.0) as f32
        })
    }
}

/// Where a view that swings `swings` times a second is after `elapsed`
/// seconds, from -1 to 1. It starts at 0, so the shake begins without a jump.
// `float` is how StarScript keeps decimals.
#[allow(clippy::cast_possible_truncation)]
fn swing(swings: [f64; 2], elapsed: f64) -> f32 {
    swings
        .iter()
        .zip(SWING_PARTS)
        .map(|(swings, part)| part * (swings * elapsed * TAU).sin())
        .sum::<f64>() as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAME: f32 = 1.0 / 60.0;

    /// The farthest `shake` moves the view to a side in `frames` frames.
    fn farthest(shake: &Shake, frames: u32) -> f32 {
        (0..frames).fold(0.0, |farthest, _| {
            tasks::frame_started(FRAME);
            let [x, y] = shake.offset();
            farthest.max(x.abs()).max(y.abs())
        })
    }

    fn is_still(shake: &Shake) -> bool {
        farthest(shake, 10) <= 0.0
    }

    #[test]
    fn cameras_do_not_shake_until_told() {
        assert!(is_still(&Shake::new()));
    }

    #[test]
    fn a_shake_moves_the_view_within_its_strength_and_fades_away() {
        let shake = Shake::new();
        shake.start(2.0, 1.0);

        let first = farthest(&shake, 20);
        let last = {
            farthest(&shake, 20);
            farthest(&shake, 20)
        };

        assert!(first > 0.5 && first <= 2.0, "{first}");
        assert!(last > 0.0 && last < first, "{last} after {first}");
        tasks::frame_started(FRAME);
        assert!(is_still(&shake));
    }

    #[test]
    fn a_shake_begins_without_a_jump() {
        let shake = Shake::new();
        shake.start(2.0, 1.0);

        assert!(shake.offset().iter().all(|side| side.abs() <= 0.0));
    }

    #[test]
    fn weaker_shakes_do_not_cut_a_stronger_one() {
        let shake = Shake::new();
        shake.start(4.0, 10.0);
        shake.start(0.1, 10.0);
        assert!(farthest(&shake, 30) > 1.0);

        // Stronger than what is left of it by now.
        tasks::frame_started(9.0);
        shake.start(1.0, 100.0);
        assert!(farthest(&shake, 30) > 0.5);
    }

    #[test]
    fn a_shake_without_strength_or_time_ends_the_one_going_on() {
        for (strength, seconds) in [
            (0.0, 1.0),
            (1.0, 0.0),
            (-1.0, 1.0),
            (f32::NAN, 1.0),
            (f32::INFINITY, 1.0),
            (1.0, f32::NAN),
        ] {
            let shake = Shake::new();
            shake.start(3.0, 5.0);
            shake.start(strength, seconds);
            assert!(is_still(&shake), "{strength} {seconds}");
        }
    }
}
