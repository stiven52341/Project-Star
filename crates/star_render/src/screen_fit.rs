//! How a game's view adapts to screens of another shape than the one it
//! was made for (decision 97).

/// What stays when the screen is wider or narrower than the game's.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FitMode {
    /// The view's height: wider screens show more at the sides, narrower
    /// ones less.
    #[default]
    KeepHeight,
    /// The view's width, as wide as the game's screen: taller screens show
    /// more above and below, wider ones less.
    KeepWidth,
    /// The whole view the game was made for, always: any screen shows
    /// more around it, at the sides or above and below.
    Expand,
}

/// How a game made for screens of one shape shows on any screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ScreenFit {
    /// What stays.
    pub mode: FitMode,
    /// The shape the game is made for, width to height: `(16, 9)`. A part
    /// of 0 makes every screen the game's shape, as if keeping the height.
    pub designed: (u32, u32),
}

impl ScreenFit {
    /// A game made for screens `designed` (width to height) that keeps
    /// what `mode` says.
    #[must_use]
    pub const fn new(mode: FitMode, designed: (u32, u32)) -> Self {
        Self { mode, designed }
    }

    /// How many times the height of the view the game was made for is
    /// shown on a screen `aspect` wide for its height: 1 if it keeps it,
    /// more where the screen is taller than the game's.
    #[must_use]
    // The parts of a shape are small, so converting them to `f32` is exact.
    #[allow(clippy::cast_precision_loss)]
    pub fn view_scale(self, aspect: f32) -> f32 {
        let (width, height) = self.designed;
        if width == 0 || height == 0 || !(aspect.is_finite() && aspect > 0.0) {
            return 1.0;
        }
        let taller = (width as f32 / height as f32) / aspect;
        match self.mode {
            FitMode::KeepHeight => 1.0,
            FitMode::KeepWidth => taller,
            FitMode::Expand => taller.max(1.0),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WIDE: (u32, u32) = (16, 9);
    const EPSILON: f32 = 1e-5;

    fn scale(mode: FitMode, width: f32, height: f32) -> f32 {
        ScreenFit::new(mode, WIDE).view_scale(width / height)
    }

    #[test]
    fn screens_of_the_game_s_shape_show_its_view() {
        for mode in [FitMode::KeepHeight, FitMode::KeepWidth, FitMode::Expand] {
            assert!((scale(mode, 16.0, 9.0) - 1.0).abs() < EPSILON);
        }
    }

    #[test]
    fn keeping_the_height_never_scales() {
        assert!((scale(FitMode::KeepHeight, 4.0, 3.0) - 1.0).abs() < EPSILON);
        assert!((scale(FitMode::KeepHeight, 21.0, 9.0) - 1.0).abs() < EPSILON);
    }

    #[test]
    fn keeping_the_width_shows_more_height_on_taller_screens() {
        assert!((scale(FitMode::KeepWidth, 4.0, 3.0) - 4.0 / 3.0).abs() < EPSILON);
        assert!((scale(FitMode::KeepWidth, 32.0, 9.0) - 0.5).abs() < EPSILON);
    }

    #[test]
    fn expanding_never_shows_less_than_the_game_s_view() {
        assert!((scale(FitMode::Expand, 4.0, 3.0) - 4.0 / 3.0).abs() < EPSILON);
        assert!((scale(FitMode::Expand, 32.0, 9.0) - 1.0).abs() < EPSILON);
    }

    #[test]
    fn shapeless_games_and_empty_screens_are_not_scaled() {
        let shapeless = ScreenFit::new(FitMode::KeepWidth, (0, 9));
        assert!((shapeless.view_scale(1.0) - 1.0).abs() < EPSILON);
        assert!((ScreenFit::new(FitMode::Expand, WIDE).view_scale(0.0) - 1.0).abs() < EPSILON);
    }
}
