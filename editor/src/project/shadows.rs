//! The shadows of the project's game (decision 100): `[shadows]` of
//! `project.toml`, which every light follows unless it sets its own,
//! chosen in Project > “Shadows…”.

use std::fs;
use std::io;
use std::path::Path;

use star_player::project::read_game_settings;
use star_script::ProjectShadows;

use super::MANIFEST_FILE_NAME;
use super::project_table::{invalid, with_table, without_project_key};

/// The header of the table.
const SHADOWS_HEADER: &str = "[shadows]";

/// The key older projects wrote the sharpest shadows with, in
/// `[project]`: `[shadows]` takes it in.
const OLDER_LIMIT_KEY: &str = "max_shadow_resolution";

/// The shadows of the game of the project in `directory`: the engine's
/// defaults if `project.toml` does not say, or cannot be read.
pub(crate) fn read_shadows(directory: &Path) -> ProjectShadows {
    fs::read_to_string(directory.join(MANIFEST_FILE_NAME))
        .ok()
        .and_then(|text| shadows_of(&text))
        .unwrap_or_default()
}

/// Makes `shadows` those of the game of the project in `directory`.
///
/// # Errors
///
/// Fails if `project.toml` cannot be read or written, or the table could
/// not be written in it (it then stays as it was).
pub(crate) fn set_shadows(directory: &Path, shadows: &ProjectShadows) -> io::Result<()> {
    let file = directory.join(MANIFEST_FILE_NAME);
    let text = fs::read_to_string(&file)?;
    fs::write(&file, with_shadows(&text, shadows)?)
}

/// The `[shadows]` table a new project starts with: the sun casts them,
/// the rest as the engine's defaults.
pub(crate) fn new_project_shadows() -> String {
    let shadows = ProjectShadows {
        directional: true,
        ..ProjectShadows::default()
    };
    with_table("", SHADOWS_HEADER, &entries(&shadows))
        .trim_start()
        .to_owned()
}

fn shadows_of(text: &str) -> Option<ProjectShadows> {
    read_game_settings(text)
        .ok()
        .map(|settings| settings.shadows)
}

/// `text` with `shadows` as its `[shadows]` table, and without the older
/// key of the sharpest shadows, which the table holds now.
fn with_shadows(text: &str, shadows: &ProjectShadows) -> io::Result<String> {
    let without_older = without_project_key(text, OLDER_LIMIT_KEY);
    let new_text = with_table(&without_older, SHADOWS_HEADER, &entries(shadows));
    if shadows_of(&new_text).as_ref() == Some(shadows) {
        Ok(new_text)
    } else {
        Err(invalid(format!(
            "{SHADOWS_HEADER} could not be written in {MANIFEST_FILE_NAME}"
        )))
    }
}

/// Every line of the table: all of them, so the file shows what the game
/// does.
fn entries(shadows: &ProjectShadows) -> Vec<String> {
    let ProjectShadows {
        directional,
        point,
        spot,
        resolution,
        max_resolution,
        sun_distance,
    } = *shadows;
    vec![
        format!("directional = {directional}"),
        format!("point = {point}"),
        format!("spot = {spot}"),
        format!("resolution = {resolution}"),
        format!("max_resolution = {max_resolution}"),
        format!("sun_distance = {sun_distance:?}"),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    const MANIFEST: &str = "[project]\nname = \"Demo\"\nmax_shadow_resolution = 512\n\n\
                            [input.actions]\njump = [\"Space\"]\n";

    #[test]
    fn older_projects_keep_their_limit_until_the_table_is_written() {
        assert_eq!(shadows_of(MANIFEST).unwrap().max_resolution, 512);

        let shadows = ProjectShadows {
            spot: true,
            sun_distance: 75.5,
            ..shadows_of(MANIFEST).unwrap()
        };
        let text = with_shadows(MANIFEST, &shadows).unwrap();

        assert_eq!(shadows_of(&text), Some(shadows));
        assert!(!text.contains(OLDER_LIMIT_KEY), "{text}");
        assert!(text.contains("max_resolution = 512"), "{text}");
        assert!(text.contains("[input.actions]\njump"), "{text}");
    }

    #[test]
    fn the_table_is_replaced_not_repeated() {
        let first = with_shadows(MANIFEST, &ProjectShadows::default()).unwrap();
        let point = ProjectShadows {
            point: true,
            ..ProjectShadows::default()
        };

        let second = with_shadows(&first, &point).unwrap();

        assert_eq!(second.matches(SHADOWS_HEADER).count(), 1);
        assert_eq!(shadows_of(&second), Some(point));
    }

    #[test]
    fn new_projects_cast_the_sun_s_shadows() {
        let text = format!("[project]\nname = \"Demo\"\n\n{}", new_project_shadows());

        let shadows = shadows_of(&text).unwrap();

        assert!(shadows.directional && !shadows.point && !shadows.spot);
        assert_eq!(shadows.resolution, ProjectShadows::default().resolution);
    }

    #[test]
    fn projects_that_cannot_be_read_follow_the_engine() {
        let directory = crate::project::TestDirectory::new("shadows_default");

        assert_eq!(read_shadows(directory.path()), ProjectShadows::default());
    }
}
