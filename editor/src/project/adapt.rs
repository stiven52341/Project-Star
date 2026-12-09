//! What windows of another shape than the game's keep of its view:
//! `adapt` in the `[project]` table of `project.toml`, chosen in the
//! Project menu.

use std::fs;
use std::io;
use std::path::Path;

use serde::Deserialize;
use star_script::ScreenAdapt;

use super::MANIFEST_FILE_NAME;
use super::project_table::{invalid, with_project_key};

/// The key of the choice.
const ADAPT_KEY: &str = "adapt";

/// The parts of `project.toml` read here.
#[derive(Debug, Default, Deserialize)]
struct AdaptFile {
    #[serde(default)]
    project: AdaptSection,
}

/// `[project]`
#[derive(Debug, Default, Deserialize)]
struct AdaptSection {
    #[serde(default)]
    adapt: Option<String>,
}

/// What windows of other shapes keep of the view of the game of the
/// project in `directory`; the default if `project.toml` does not say, or
/// cannot be read.
pub(crate) fn read_adapt(directory: &Path) -> ScreenAdapt {
    fs::read_to_string(directory.join(MANIFEST_FILE_NAME))
        .ok()
        .and_then(|text| adapt_of(&text))
        .unwrap_or_default()
}

/// Makes windows of other shapes keep what `choice` says of the view of
/// the game of the project in `directory`.
///
/// # Errors
///
/// Fails if `project.toml` cannot be read or written, or has no
/// `[project]` table to write in (it then stays as it was).
pub(crate) fn set_adapt(directory: &Path, choice: ScreenAdapt) -> io::Result<()> {
    let file = directory.join(MANIFEST_FILE_NAME);
    let text = fs::read_to_string(&file)?;
    fs::write(&file, with_adapt(&text, choice)?)
}

fn adapt_of(text: &str) -> Option<ScreenAdapt> {
    let file: AdaptFile = toml::from_str(text).ok()?;
    ScreenAdapt::from_name(&file.project.adapt?)
}

fn with_adapt(text: &str, choice: ScreenAdapt) -> io::Result<String> {
    let value = toml::Value::String(choice.name().to_owned());
    let new_text = with_project_key(text, ADAPT_KEY, &value)?;
    if adapt_of(&new_text) == Some(choice) {
        Ok(new_text)
    } else {
        Err(invalid(format!(
            "{ADAPT_KEY} could not be written in {MANIFEST_FILE_NAME}"
        )))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MANIFEST: &str = "[project]\nname = \"Demo\"\n\n[input.actions]\n";

    #[test]
    fn the_choice_is_written_by_name_into_the_project_table() {
        let expand = with_adapt(MANIFEST, ScreenAdapt::Expand).unwrap();
        let width = with_adapt(&expand, ScreenAdapt::KeepWidth).unwrap();

        assert_eq!(
            expand,
            "[project]\nname = \"Demo\"\nadapt = \"expand\"\n\n[input.actions]\n"
        );
        assert_eq!(adapt_of(&width), Some(ScreenAdapt::KeepWidth));
        assert_eq!(width.matches(ADAPT_KEY).count(), 1);
    }

    #[test]
    fn projects_that_do_not_say_keep_the_height() {
        let directory = crate::project::TestDirectory::new("adapt_default");

        assert_eq!(read_adapt(directory.path()), ScreenAdapt::KeepHeight);
        assert_eq!(adapt_of(MANIFEST), None);
    }
}
