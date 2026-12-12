//! What a game declares outside its scripts, in its project settings.

/// An input action of the game, as declared in `project.toml`:
/// `jump = ["Space", "GamepadSouth"]`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputAction {
    /// The name scripts use: `Input.is_down("jump")`.
    pub name: String,
    /// The names of its bindings (`"Space"`, `"MouseLeft"`, `"Touch"`,
    /// `"GamepadSouth"`…). The engine checks them when the game starts.
    pub bindings: Vec<String>,
}

/// The scene a game without a `Game` class plays.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MainScene {
    /// Its path in the asset folder: `scenes/level.scene`.
    pub path: String,
    /// The title of the game's window.
    pub title: String,
}

/// When a game shows its frames-per-second counter from the start
/// (decision 85): `show_fps` in `project.toml`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ShowFps {
    /// When the editor plays it (“Play” and “Play compiled”), not once it
    /// is exported.
    #[default]
    Editor,
    /// Always, exported games too.
    Always,
    /// Never: only F3 or `Debug.show_fps` show it.
    Never,
}

impl ShowFps {
    /// Every choice, in the order they are offered.
    pub const ALL: [Self; 3] = [Self::Editor, Self::Always, Self::Never];

    /// The word `project.toml` writes it with.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Editor => "editor",
            Self::Always => "always",
            Self::Never => "never",
        }
    }

    /// The choice written as `name`, if it is one.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|choice| choice.name() == name)
    }
}

/// The shape a game is made for, width to height: `aspect` in
/// `project.toml`. Its window opens with this shape, and the editor shows
/// its cameras' views with it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AspectProfile {
    /// 16:9, most monitors, televisions and laptops.
    #[default]
    Wide,
    /// 16:10, many laptops and tablets.
    Laptop,
    /// 4:3, older monitors and many tablets.
    Classic,
    /// 21:9, ultrawide monitors.
    Ultrawide,
    /// 1:1, a square.
    Square,
    /// 9:16, phones held upright.
    TallPhone,
    /// 3:4, tablets held upright.
    TallTablet,
}

impl AspectProfile {
    /// Every profile, in the order they are offered.
    pub const ALL: [Self; 7] = [
        Self::Wide,
        Self::Laptop,
        Self::Classic,
        Self::Ultrawide,
        Self::Square,
        Self::TallPhone,
        Self::TallTablet,
    ];

    /// Its width and height, in the smallest whole numbers: `(16, 9)`.
    #[must_use]
    pub const fn parts(self) -> (u32, u32) {
        match self {
            Self::Wide => (16, 9),
            Self::Laptop => (16, 10),
            Self::Classic => (4, 3),
            Self::Ultrawide => (21, 9),
            Self::Square => (1, 1),
            Self::TallPhone => (9, 16),
            Self::TallTablet => (3, 4),
        }
    }

    /// Its width over its height: `16 / 9` for 16:9.
    #[must_use]
    // The parts are below 100, so converting them to `f32` is exact.
    #[allow(clippy::cast_precision_loss)]
    pub const fn ratio(self) -> f32 {
        let (width, height) = self.parts();
        width as f32 / height as f32
    }

    /// The text `project.toml` writes it with: `"16:9"`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Wide => "16:9",
            Self::Laptop => "16:10",
            Self::Classic => "4:3",
            Self::Ultrawide => "21:9",
            Self::Square => "1:1",
            Self::TallPhone => "9:16",
            Self::TallTablet => "3:4",
        }
    }

    /// The profile written as `name`, if it is one.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|profile| profile.name() == name)
    }
}

/// What screens of another shape than the game's keep of its view:
/// `adapt` in `project.toml`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ScreenAdapt {
    /// Its height: wider screens show more at the sides.
    #[default]
    KeepHeight,
    /// Its width: taller screens show more above and below.
    KeepWidth,
    /// All of it: any screen shows more around it.
    Expand,
    /// Exactly it, in the largest part of the screen of the game's shape:
    /// black bars fill the rest.
    Bars,
}

impl ScreenAdapt {
    /// Every choice, in the order they are offered.
    pub const ALL: [Self; 4] = [Self::KeepHeight, Self::KeepWidth, Self::Expand, Self::Bars];

    /// The word `project.toml` writes it with.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::KeepHeight => "keep_height",
            Self::KeepWidth => "keep_width",
            Self::Expand => "expand",
            Self::Bars => "bars",
        }
    }

    /// The choice written as `name`, if it is one.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|choice| choice.name() == name)
    }
}

/// How many texels wide the shadows of lights that follow the project
/// are, when it does not say.
pub const DEFAULT_SHADOW_RESOLUTION: u32 = 1024;
/// How many texels wide the sharpest shadows are, when the project does
/// not lower them.
pub const DEFAULT_MAX_SHADOW_RESOLUTION: u32 = 4096;
/// How far from the camera the sun's shadow reaches, in world units, when
/// the project does not say.
pub const DEFAULT_SUN_SHADOW_DISTANCE: f32 = 50.0;

/// The project's shadows, which every light follows unless it sets its own
/// (decision 100): `[shadows]` in `project.toml`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ProjectShadows {
    /// Whether directional lights cast a shadow.
    pub directional: bool,
    /// Whether point lights cast a shadow.
    pub point: bool,
    /// Whether spot lights cast a shadow.
    pub spot: bool,
    /// How many texels wide their shadow maps are: 512, 1024, 2048 or 4096.
    pub resolution: u32,
    /// How many texels wide the sharpest shadow maps of any light are, its
    /// own included: 512, 1024, 2048 or 4096.
    pub max_resolution: u32,
    /// How far from the camera the sun's shadow reaches, in world units.
    pub sun_distance: f32,
}

impl Default for ProjectShadows {
    /// No light casts a shadow unless it says so, as before projects had
    /// shadow settings.
    fn default() -> Self {
        Self {
            directional: false,
            point: false,
            spot: false,
            resolution: DEFAULT_SHADOW_RESOLUTION,
            max_resolution: DEFAULT_MAX_SHADOW_RESOLUTION,
            sun_distance: DEFAULT_SUN_SHADOW_DISTANCE,
        }
    }
}

/// Project settings that change how scripts are compiled.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct GameSettings {
    /// The input actions of the game.
    pub actions: Vec<InputAction>,
    /// What the game plays when no class extends `Game`, if anything.
    pub main_scene: Option<MainScene>,
    /// When the game shows its frames per second from the start.
    pub show_fps: ShowFps,
    /// The groups of sounds and their volumes when the game starts
    /// (decision 87), by name.
    pub sound_groups: Vec<(String, f32)>,
    /// The game's shadows.
    pub shadows: ProjectShadows,
    /// The shape the game is made for: its window opens with it.
    pub aspect: AspectProfile,
    /// What windows of other shapes keep of the game's view.
    pub adapt: ScreenAdapt,
}

impl GameSettings {
    /// Whether an action called `name` is declared.
    #[must_use]
    pub fn has_action(&self, name: &str) -> bool {
        self.actions.iter().any(|action| action.name == name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fps_choices_are_written_with_their_names() {
        for choice in ShowFps::ALL {
            assert_eq!(ShowFps::from_name(choice.name()), Some(choice));
        }
        assert_eq!(ShowFps::from_name("sometimes"), None);
        assert_eq!(ShowFps::default(), ShowFps::Editor);
    }

    #[test]
    fn aspect_profiles_are_written_with_their_names() {
        for profile in AspectProfile::ALL {
            assert_eq!(AspectProfile::from_name(profile.name()), Some(profile));
            let (width, height) = profile.parts();
            assert_eq!(profile.name(), format!("{width}:{height}"));
        }
        assert_eq!(AspectProfile::from_name("16x9"), None);
        assert_eq!(AspectProfile::default(), AspectProfile::Wide);
        assert!((AspectProfile::TallPhone.ratio() - 0.5625).abs() < 1e-6);
    }

    #[test]
    fn adapt_choices_are_written_with_their_names() {
        for choice in ScreenAdapt::ALL {
            assert_eq!(ScreenAdapt::from_name(choice.name()), Some(choice));
        }
        assert_eq!(ScreenAdapt::from_name("stretch"), None);
        assert_eq!(ScreenAdapt::default(), ScreenAdapt::KeepHeight);
    }

    #[test]
    fn declared_actions_are_found_by_name() {
        let settings = GameSettings {
            actions: vec![InputAction {
                name: "jump".to_owned(),
                bindings: vec!["Space".to_owned()],
            }],
            main_scene: None,
            ..Default::default()
        };

        assert!(settings.has_action("jump"));
        assert!(!settings.has_action("jupm"));
    }
}
