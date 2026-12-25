//! How a game's view adapts to screens of another shape than the one it
//! was made for (decision 97).

use star_math::Vec2;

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
    /// Exactly the view the game was made for, in the largest part of the
    /// screen of its shape: the rest, at the sides or above and below, is
    /// black.
    Bars,
}

/// A part of a screen, in pixels (or points) from its top-left corner.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScreenArea {
    /// From the screen's left side to the part's.
    pub x: f32,
    /// From the screen's top side to the part's.
    pub y: f32,
    /// How wide the part is.
    pub width: f32,
    /// How tall the part is.
    pub height: f32,
}

impl ScreenArea {
    /// The whole of a screen `width` by `height`.
    #[must_use]
    pub const fn whole(width: f32, height: f32) -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            width,
            height,
        }
    }

    /// Its width over its height, or `None` if it is empty.
    #[must_use]
    pub fn aspect_ratio(self) -> Option<f32> {
        (self.width > 0.0 && self.height > 0.0).then_some(self.width / self.height)
    }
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

    /// The width over the height of the game's shape, if it has one.
    // The parts of a shape are small, so converting them to `f32` is exact.
    #[allow(clippy::cast_precision_loss)]
    fn designed_aspect(self) -> Option<f32> {
        let (width, height) = self.designed;
        (width > 0 && height > 0).then_some(width as f32 / height as f32)
    }

    /// The part of a screen `width` by `height` the game is shown in: the
    /// whole screen, or with bars the largest part of the game's shape in
    /// its middle.
    #[must_use]
    pub fn shown_area(self, width: f32, height: f32) -> ScreenArea {
        let whole = ScreenArea::whole(width, height);
        let (FitMode::Bars, Some(designed), Some(aspect)) =
            (self.mode, self.designed_aspect(), whole.aspect_ratio())
        else {
            return whole;
        };
        let (shown_width, shown_height) = if aspect > designed {
            (height * designed, height)
        } else {
            (width, width / designed)
        };
        ScreenArea {
            x: (width - shown_width) / 2.0,
            y: (height - shown_height) / 2.0,
            width: shown_width,
            height: shown_height,
        }
    }

    /// How many times the height of the view the game was made for is
    /// shown on a screen `aspect` wide for its height (in the part of it
    /// the game is shown in, with bars): 1 if it keeps it, more where the
    /// screen is taller than the game's.
    #[must_use]
    pub fn view_scale(self, aspect: f32) -> f32 {
        let Some(designed) = self.designed_aspect() else {
            return 1.0;
        };
        if !(aspect.is_finite() && aspect > 0.0) {
            return 1.0;
        }
        let taller = designed / aspect;
        match self.mode {
            FitMode::KeepHeight | FitMode::Bars => 1.0,
            FitMode::KeepWidth => taller,
            FitMode::Expand => taller.max(1.0),
        }
    }

    /// The width and height of the world that a flat camera shows on a
    /// screen `width` by `height` for each unit of its view height, or
    /// `None` on an empty screen, which shows nothing.
    #[must_use]
    pub fn shown_per_view_height(self, width: f32, height: f32) -> Option<Vec2> {
        let aspect = self.shown_area(width, height).aspect_ratio()?;
        let scale = self.view_scale(aspect);
        Some(Vec2::new(scale * aspect, scale))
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
        for mode in [
            FitMode::KeepHeight,
            FitMode::KeepWidth,
            FitMode::Expand,
            FitMode::Bars,
        ] {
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
    fn bars_show_the_game_s_shape_in_the_middle_of_the_screen() {
        let bars = ScreenFit::new(FitMode::Bars, WIDE);

        let pillars = bars.shown_area(1000.0, 360.0);
        let letters = bars.shown_area(640.0, 480.0);

        assert_eq!(
            pillars,
            ScreenArea {
                x: 180.0,
                y: 0.0,
                width: 640.0,
                height: 360.0
            }
        );
        assert_eq!(
            letters,
            ScreenArea {
                x: 0.0,
                y: 60.0,
                width: 640.0,
                height: 360.0
            }
        );
        assert!((scale(FitMode::Bars, 4.0, 3.0) - 1.0).abs() < EPSILON);
    }

    #[test]
    fn other_modes_and_shapeless_games_show_the_whole_screen() {
        let whole = ScreenArea::whole(640.0, 480.0);

        assert_eq!(
            ScreenFit::new(FitMode::Expand, WIDE).shown_area(640.0, 480.0),
            whole
        );
        assert_eq!(
            ScreenFit::new(FitMode::Bars, (0, 9)).shown_area(640.0, 480.0),
            whole
        );
        assert_eq!(ScreenArea::whole(0.0, 480.0).aspect_ratio(), None);
    }

    #[test]
    fn the_world_shown_follows_the_part_of_the_screen_the_game_is_in() {
        let shown =
            |mode, width, height| ScreenFit::new(mode, (2, 1)).shown_per_view_height(width, height);

        assert_eq!(
            shown(FitMode::KeepHeight, 100.0, 100.0),
            Some(Vec2::new(1.0, 1.0))
        );
        assert_eq!(
            shown(FitMode::KeepWidth, 100.0, 100.0),
            Some(Vec2::new(2.0, 2.0))
        );
        assert_eq!(
            shown(FitMode::Bars, 100.0, 100.0),
            Some(Vec2::new(2.0, 1.0))
        );
        assert_eq!(shown(FitMode::KeepHeight, 100.0, 0.0), None);
    }

    #[test]
    fn shapeless_games_and_empty_screens_are_not_scaled() {
        let shapeless = ScreenFit::new(FitMode::KeepWidth, (0, 9));
        assert!((shapeless.view_scale(1.0) - 1.0).abs() < EPSILON);
        assert!((ScreenFit::new(FitMode::Expand, WIDE).view_scale(0.0) - 1.0).abs() < EPSILON);
    }
}
