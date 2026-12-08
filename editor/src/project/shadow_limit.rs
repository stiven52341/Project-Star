//! The sharpest shadows of the project's game (decision 95):
//! `max_shadow_resolution` in the `[project]` table of `project.toml`, in
//! texels, chosen in the Project menu.

use std::fs;
use std::io;
use std::path::Path;

use serde::Deserialize;
use star_engine::prelude::ShadowResolution;

use super::MANIFEST_FILE_NAME;
use super::project_table::{invalid, with_project_key};

/// The key of the choice.
const SHADOW_LIMIT_KEY: &str = "max_shadow_resolution";

/// The parts of `project.toml` read here.
#[derive(Debug, Default, Deserialize)]
struct ShadowLimitFile {
    #[serde(default)]
    project: ShadowLimitSection,
}

/// `[project]`
#[derive(Debug, Default, Deserialize)]
struct ShadowLimitSection {
    #[serde(default)]
    max_shadow_resolution: Option<u32>,
}

/// The sharpest shadows of the game of the project in `directory`: the
/// sharpest there are if `project.toml` does not say, or cannot be read.
pub(crate) fn read_shadow_limit(directory: &Path) -> ShadowResolution {
    fs::read_to_string(directory.join(MANIFEST_FILE_NAME))
        .ok()
        .and_then(|text| shadow_limit_of(&text))
        .unwrap_or(ShadowResolution::Ultra)
}

/// Makes the shadows of the game of the project in `directory` no sharper
/// than `limit`.
///
/// # Errors
///
/// Fails if `project.toml` cannot be read or written, or has no
/// `[project]` table to write in (it then stays as it was).
pub(crate) fn set_shadow_limit(directory: &Path, limit: ShadowResolution) -> io::Result<()> {
    let file = directory.join(MANIFEST_FILE_NAME);
    let text = fs::read_to_string(&file)?;
    fs::write(&file, with_shadow_limit(&text, limit)?)
}

fn shadow_limit_of(text: &str) -> Option<ShadowResolution> {
    let file: ShadowLimitFile = toml::from_str(text).ok()?;
    ShadowResolution::from_texels(file.project.max_shadow_resolution?)
}

fn with_shadow_limit(text: &str, limit: ShadowResolution) -> io::Result<String> {
    let value = toml::Value::Integer(i64::from(limit.texels()));
    let new_text = with_project_key(text, SHADOW_LIMIT_KEY, &value)?;
    if shadow_limit_of(&new_text) == Some(limit) {
        Ok(new_text)
    } else {
        Err(invalid(format!(
            "{SHADOW_LIMIT_KEY} could not be written in {MANIFEST_FILE_NAME}"
        )))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MANIFEST: &str = "[project]\nname = \"Demo\"\n\n[input.actions]\n";

    #[test]
    fn the_limit_is_written_in_texels_into_the_project_table() {
        let low = with_shadow_limit(MANIFEST, ShadowResolution::Low).unwrap();
        let high = with_shadow_limit(&low, ShadowResolution::High).unwrap();

        assert_eq!(
            low,
            "[project]\nname = \"Demo\"\nmax_shadow_resolution = 512\n\n[input.actions]\n"
        );
        assert_eq!(shadow_limit_of(&high), Some(ShadowResolution::High));
        assert_eq!(high.matches(SHADOW_LIMIT_KEY).count(), 1);
    }

    #[test]
    fn projects_that_do_not_say_cast_the_sharpest_shadows() {
        let directory = crate::project::TestDirectory::new("shadow_limit_default");

        assert_eq!(read_shadow_limit(directory.path()), ShadowResolution::Ultra);
        assert_eq!(shadow_limit_of(MANIFEST), None);
    }
}
