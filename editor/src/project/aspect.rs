//! The shape the project's game is made for: `aspect` in the `[project]`
//! table of `project.toml`, chosen in the Project menu.

use std::fs;
use std::io;
use std::path::Path;

use serde::Deserialize;
use star_script::AspectProfile;

use super::MANIFEST_FILE_NAME;
use super::project_table::{invalid, with_project_key};

/// The key of the choice.
const ASPECT_KEY: &str = "aspect";

/// The parts of `project.toml` read here.
#[derive(Debug, Default, Deserialize)]
struct AspectFile {
    #[serde(default)]
    project: AspectSection,
}

/// `[project]`
#[derive(Debug, Default, Deserialize)]
struct AspectSection {
    #[serde(default)]
    aspect: Option<String>,
}

/// The shape the game of the project in `directory` is made for; the
/// default if `project.toml` does not say, or cannot be read.
pub(crate) fn read_aspect(directory: &Path) -> AspectProfile {
    fs::read_to_string(directory.join(MANIFEST_FILE_NAME))
        .ok()
        .and_then(|text| aspect_of(&text))
        .unwrap_or_default()
}

/// Makes the game of the project in `directory` for the shape `profile`.
///
/// # Errors
///
/// Fails if `project.toml` cannot be read or written, or has no
/// `[project]` table to write in (it then stays as it was).
pub(crate) fn set_aspect(directory: &Path, profile: AspectProfile) -> io::Result<()> {
    let file = directory.join(MANIFEST_FILE_NAME);
    let text = fs::read_to_string(&file)?;
    fs::write(&file, with_aspect(&text, profile)?)
}

fn aspect_of(text: &str) -> Option<AspectProfile> {
    let file: AspectFile = toml::from_str(text).ok()?;
    AspectProfile::from_name(&file.project.aspect?)
}

fn with_aspect(text: &str, profile: AspectProfile) -> io::Result<String> {
    let value = toml::Value::String(profile.name().to_owned());
    let new_text = with_project_key(text, ASPECT_KEY, &value)?;
    if aspect_of(&new_text) == Some(profile) {
        Ok(new_text)
    } else {
        Err(invalid(format!(
            "{ASPECT_KEY} could not be written in {MANIFEST_FILE_NAME}"
        )))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MANIFEST: &str = "[project]\nname = \"Demo\"\n\n[input.actions]\n";

    #[test]
    fn the_profile_is_written_by_name_into_the_project_table() {
        let classic = with_aspect(MANIFEST, AspectProfile::Classic).unwrap();
        let upright = with_aspect(&classic, AspectProfile::TallPhone).unwrap();

        assert_eq!(
            classic,
            "[project]\nname = \"Demo\"\naspect = \"4:3\"\n\n[input.actions]\n"
        );
        assert_eq!(aspect_of(&upright), Some(AspectProfile::TallPhone));
        assert_eq!(upright.matches(ASPECT_KEY).count(), 1);
    }

    #[test]
    fn projects_that_do_not_say_are_made_for_wide_screens() {
        let directory = crate::project::TestDirectory::new("aspect_default");

        assert_eq!(read_aspect(directory.path()), AspectProfile::Wide);
        assert_eq!(aspect_of(MANIFEST), None);
    }
}
