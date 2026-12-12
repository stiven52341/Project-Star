//! The parts of `project.toml` that change how scripts are compiled and
//! played: the input actions scripts name, the scene a game without a
//! `Game` class plays, and how the game looks (its screen, its shadows).
//! The editor's check reads them here too.

use std::collections::BTreeMap;

use serde::Deserialize;
use star_engine::prelude::{FitMode, ShadowResolution, ShadowSettings};
use star_script::{
    AspectProfile, GameSettings, InputAction, MainScene, ProjectShadows, ScreenAdapt, ShowFps,
};

/// The parts of `project.toml` that change how scripts are compiled; the
/// rest of the file is read by the project's manifest.
#[derive(Debug, Default, Deserialize)]
struct ScriptSettingsFile {
    #[serde(default)]
    project: ProjectSection,
    #[serde(default)]
    input: InputSection,
    #[serde(default)]
    audio: AudioSection,
    #[serde(default)]
    shadows: ShadowsSection,
}

/// `[shadows]`: what it leaves out is the engine's default.
#[derive(Debug, Default, Deserialize)]
struct ShadowsSection {
    /// Whether directional lights that follow the project cast a shadow.
    #[serde(default)]
    directional: Option<bool>,
    /// Whether point lights that follow the project cast a shadow.
    #[serde(default)]
    point: Option<bool>,
    /// Whether spot lights that follow the project cast a shadow.
    #[serde(default)]
    spot: Option<bool>,
    /// How many texels wide their shadow maps are.
    #[serde(default)]
    resolution: Option<u32>,
    /// How many texels wide the sharpest shadow maps are.
    #[serde(default)]
    max_resolution: Option<u32>,
    /// How far from the camera the sun's shadow reaches.
    #[serde(default)]
    sun_distance: Option<f32>,
}

/// `[audio]`
#[derive(Debug, Default, Deserialize)]
struct AudioSection {
    /// `[audio.groups]`: `music = 0.8`, the volume each group starts at.
    #[serde(default)]
    groups: BTreeMap<String, f32>,
}

/// `[project]`: only what scripts need of it.
#[derive(Debug, Default, Deserialize)]
struct ProjectSection {
    /// The project's name, the title of its window.
    #[serde(default)]
    name: String,
    /// The scene played when no class extends `Game`, in the assets folder.
    #[serde(default)]
    main_scene: Option<String>,
    /// When the frames per second are shown: `"editor"`, `"always"` or
    /// `"never"`.
    #[serde(default)]
    show_fps: Option<String>,
    /// How many texels wide the sharpest shadow maps are: 512, 1024, 2048
    /// or 4096. Written by projects older than `[shadows]`, whose
    /// `max_resolution` wins over it.
    #[serde(default)]
    max_shadow_resolution: Option<u32>,
    /// The shape the game is made for: `"16:9"`, `"4:3"`…
    #[serde(default)]
    aspect: Option<String>,
    /// What windows of other shapes keep of the view: `"keep_height"`,
    /// `"keep_width"`, `"expand"` or `"bars"`.
    #[serde(default)]
    adapt: Option<String>,
}

/// `[input]`
#[derive(Debug, Default, Deserialize)]
struct InputSection {
    /// `[input.actions]`: `jump = ["Space", "GamepadSouth"]`.
    #[serde(default)]
    actions: BTreeMap<String, Vec<String>>,
}

/// What the engine keeps of a game's view on windows of other shapes, as
/// its project's `adapt` says.
#[must_use]
pub const fn fit_mode(adapt: ScreenAdapt) -> FitMode {
    match adapt {
        ScreenAdapt::KeepHeight => FitMode::KeepHeight,
        ScreenAdapt::KeepWidth => FitMode::KeepWidth,
        ScreenAdapt::Expand => FitMode::Expand,
        ScreenAdapt::Bars => FitMode::Bars,
    }
}

/// The project's shadows as `[shadows]` gives them, with the limit older
/// projects wrote as `max_shadow_resolution` in `[project]`.
fn project_shadows(
    section: &ShadowsSection,
    older_limit: Option<u32>,
) -> Result<ProjectShadows, String> {
    let default = ProjectShadows::default();
    let texels = |name: &str, given: Option<u32>, otherwise: u32| match given {
        Some(texels) if ShadowResolution::from_texels(texels).is_none() => {
            Err(format!("{name} is 512, 1024, 2048 or 4096, not {texels}"))
        }
        given => Ok(given.unwrap_or(otherwise)),
    };
    let (limit_name, limit) = match section.max_resolution {
        Some(texels) => ("max_resolution", Some(texels)),
        None => ("max_shadow_resolution", older_limit),
    };
    let max_resolution = texels(limit_name, limit, default.max_resolution)?;
    let sun_distance = section.sun_distance.unwrap_or(default.sun_distance);
    if !(sun_distance.is_finite() && sun_distance > 0.0) {
        return Err(format!(
            "sun_distance is a positive number, not {sun_distance}"
        ));
    }
    Ok(ProjectShadows {
        directional: section.directional.unwrap_or(default.directional),
        point: section.point.unwrap_or(default.point),
        spot: section.spot.unwrap_or(default.spot),
        resolution: texels("resolution", section.resolution, default.resolution)?,
        max_resolution,
        sun_distance,
    })
}

/// The engine's shadow settings for a project's `shadows`, which were
/// checked when `project.toml` was read.
#[must_use]
pub fn shadow_settings(shadows: &ProjectShadows) -> ShadowSettings {
    let resolution = |texels| ShadowResolution::from_texels(texels).unwrap_or_default();
    let settings = ShadowSettings::default()
        .with_directional(shadows.directional)
        .with_point(shadows.point)
        .with_spot(shadows.spot)
        .with_resolution(resolution(shadows.resolution))
        .with_max_resolution(resolution(shadows.max_resolution));
    settings
        .with_sun_distance(shadows.sun_distance)
        .unwrap_or(settings)
}

/// The settings scripts are compiled with, read from the text of
/// `project.toml`.
///
/// # Errors
///
/// Returns why the text is not valid TOML, or why `[input.actions]` is not
/// a table of lists of binding names.
pub fn read_game_settings(text: &str) -> Result<GameSettings, String> {
    let file: ScriptSettingsFile =
        toml::from_str(text).map_err(|error| error.message().to_owned())?;
    let actions = file
        .input
        .actions
        .into_iter()
        .map(|(name, bindings)| InputAction { name, bindings })
        .collect();
    let show_fps = match file.project.show_fps.as_deref() {
        None => ShowFps::default(),
        Some(name) => ShowFps::from_name(name).ok_or_else(|| {
            let choices: Vec<&str> = ShowFps::ALL.iter().map(|choice| choice.name()).collect();
            format!(
                "show_fps is one of \"{}\", not \"{name}\"",
                choices.join("\", \"")
            )
        })?,
    };
    let shadows = project_shadows(&file.shadows, file.project.max_shadow_resolution)?;
    let aspect = match file.project.aspect.as_deref() {
        None => AspectProfile::default(),
        Some(name) => AspectProfile::from_name(name).ok_or_else(|| {
            let profiles: Vec<&str> = AspectProfile::ALL
                .iter()
                .map(|profile| profile.name())
                .collect();
            format!(
                "aspect is one of \"{}\", not \"{name}\"",
                profiles.join("\", \"")
            )
        })?,
    };
    let adapt = match file.project.adapt.as_deref() {
        None => ScreenAdapt::default(),
        Some(name) => ScreenAdapt::from_name(name).ok_or_else(|| {
            let choices: Vec<&str> = ScreenAdapt::ALL
                .iter()
                .map(|choice| choice.name())
                .collect();
            format!(
                "adapt is one of \"{}\", not \"{name}\"",
                choices.join("\", \"")
            )
        })?,
    };
    let title = file.project.name;
    let main_scene = file
        .project
        .main_scene
        .map(|path| MainScene { path, title });
    if let Some((group, volume)) = file
        .audio
        .groups
        .iter()
        .find(|(_, volume)| !(volume.is_finite() && **volume >= 0.0))
    {
        return Err(format!(
            "the sound group \"{group}\" cannot start at a volume of {volume}"
        ));
    }
    Ok(GameSettings {
        actions,
        main_scene,
        show_fps,
        sound_groups: file.audio.groups.into_iter().collect(),
        shadows,
        aspect,
        adapt,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sound_groups_start_at_their_volume() {
        let settings = read_game_settings("[audio.groups]\nmusic = 0.5\neffects = 1.0\n").unwrap();

        assert_eq!(
            settings.sound_groups,
            [("effects".to_owned(), 1.0), ("music".to_owned(), 0.5)]
        );
        assert!(read_game_settings("[audio.groups]\nmusic = -1.0\n").is_err());
    }

    #[test]
    fn projects_say_which_lights_cast_shadows() {
        let read = |text: &str| read_game_settings(text).map(|settings| settings.shadows);

        assert_eq!(
            read("[project]\nname = \"Demo\"\n"),
            Ok(ProjectShadows::default())
        );
        let shadows = read(
            "[shadows]\ndirectional = true\nspot = true\nresolution = 2048\n\
             max_resolution = 2048\nsun_distance = 120.0\n",
        )
        .unwrap();
        assert_eq!(
            shadows,
            ProjectShadows {
                directional: true,
                point: false,
                spot: true,
                resolution: 2048,
                max_resolution: 2048,
                sun_distance: 120.0,
            }
        );
        for (broken, word) in [
            ("[shadows]\nresolution = 3000\n", "3000"),
            ("[shadows]\nmax_resolution = 100\n", "100"),
            ("[shadows]\nsun_distance = 0.0\n", "sun_distance"),
            ("[shadows]\nsun_distance = -1.0\n", "sun_distance"),
        ] {
            let error = read(broken).unwrap_err();
            assert!(error.contains(word), "{error}");
        }
    }

    #[test]
    fn older_projects_keep_their_shadow_limit() {
        let limit = |text: &str| read_game_settings(text).map(|s| s.shadows.max_resolution);

        assert_eq!(limit("[project]\nmax_shadow_resolution = 2048\n"), Ok(2048));
        assert_eq!(
            limit("[project]\nmax_shadow_resolution = 2048\n[shadows]\nmax_resolution = 512\n"),
            Ok(512),
            "[shadows] wins"
        );
        let error = limit("[project]\nmax_shadow_resolution = 3000\n").unwrap_err();
        assert!(error.contains("3000"), "{error}");
    }

    #[test]
    fn the_engine_casts_the_project_s_shadows() {
        assert_eq!(
            shadow_settings(&ProjectShadows::default()),
            ShadowSettings::default(),
            "the defaults of both agree"
        );
        let shadows = ProjectShadows {
            point: true,
            resolution: 512,
            max_resolution: 2048,
            sun_distance: 30.0,
            ..ProjectShadows::default()
        };

        let settings = shadow_settings(&shadows);

        assert!(settings.point() && !settings.directional() && !settings.spot());
        assert_eq!(settings.resolution(), ShadowResolution::Low);
        assert_eq!(settings.max_resolution(), ShadowResolution::High);
        assert_eq!(settings.sun_distance(), 30.0);
    }

    #[test]
    fn games_are_made_for_the_project_s_aspect() {
        let read = |text: &str| read_game_settings(text).map(|settings| settings.aspect);

        assert_eq!(
            read("[project]\nname = \"Demo\"\n"),
            Ok(AspectProfile::Wide)
        );
        assert_eq!(
            read("[project]\naspect = \"9:16\"\n"),
            Ok(AspectProfile::TallPhone)
        );
        let error = read("[project]\naspect = \"5:4\"\n").unwrap_err();
        assert!(
            error.contains("\"4:3\"") && error.contains("5:4"),
            "{error}"
        );
    }

    #[test]
    fn games_adapt_to_other_screens_as_the_project_says() {
        let read = |text: &str| read_game_settings(text).map(|settings| settings.adapt);

        assert_eq!(
            read("[project]\nname = \"Demo\"\n"),
            Ok(ScreenAdapt::KeepHeight)
        );
        assert_eq!(
            read("[project]\nadapt = \"expand\"\n"),
            Ok(ScreenAdapt::Expand)
        );
        let error = read("[project]\nadapt = \"stretch\"\n").unwrap_err();
        assert!(
            error.contains("\"keep_width\"") && error.contains("stretch"),
            "{error}"
        );
    }

    #[test]
    fn the_fps_are_shown_as_the_project_says() {
        let read = |text: &str| read_game_settings(text).map(|settings| settings.show_fps);

        assert_eq!(read("[project]\nname = \"Demo\"\n"), Ok(ShowFps::Editor));
        assert_eq!(
            read("[project]\nshow_fps = \"always\"\n"),
            Ok(ShowFps::Always)
        );
        let error = read("[project]\nshow_fps = \"often\"\n").unwrap_err();
        assert!(
            error.contains("\"never\"") && error.contains("often"),
            "{error}"
        );
    }

    #[test]
    fn the_main_scene_is_played_with_the_name_of_the_project() {
        let text = "[project]\nname = \"Demo\"\nmain_scene = \"scenes/one.scene\"\n";

        let settings = read_game_settings(text).expect("valid settings");

        assert_eq!(
            settings.main_scene,
            Some(MainScene {
                path: "scenes/one.scene".to_owned(),
                title: "Demo".to_owned(),
            })
        );
    }

    #[test]
    fn actions_are_read_with_their_bindings() {
        let text =
            "[project]\nname = \"Demo\"\n\n[input.actions]\njump = [\"Space\", \"GamepadSouth\"]\n";

        let settings = read_game_settings(text).expect("valid settings");

        assert_eq!(
            settings.actions,
            [InputAction {
                name: "jump".to_owned(),
                bindings: vec!["Space".to_owned(), "GamepadSouth".to_owned()],
            }]
        );
    }

    #[test]
    fn projects_without_actions_have_none() {
        let settings = read_game_settings("[project]\nname = \"Demo\"\n").expect("valid");

        assert_eq!(settings.actions, []);
    }

    #[test]
    fn actions_must_be_lists_of_names() {
        assert!(read_game_settings("[input.actions]\njump = \"Space\"\n").is_err());
        assert!(read_game_settings("[input]\nactions = 3\n").is_err());
    }
}
