//! Writing a key of the `[project]` table of `project.toml`, or a whole
//! table of its own.
//!
//! The file is the user's: its comments and order are kept, so lines are
//! written into its text rather than the whole file rewritten.

use std::io;

use super::MANIFEST_FILE_NAME;

/// The header of the table.
const PROJECT_HEADER: &str = "[project]";

/// `text` with `key = value` in its `[project]` table: in place of the line
/// of `key` it had, or after the table's last line.
///
/// # Errors
///
/// Fails if `text` has no `[project]` table.
pub(super) fn with_project_key(text: &str, key: &str, value: &toml::Value) -> io::Result<String> {
    let line = format!("{key} = {value}");
    let mut lines: Vec<&str> = text.lines().collect();
    let header = lines
        .iter()
        .position(|line| line.trim() == PROJECT_HEADER)
        .ok_or_else(|| {
            invalid(format!(
                "{MANIFEST_FILE_NAME} has no {PROJECT_HEADER} table"
            ))
        })?;
    let table_end = table_end(&lines, header);
    let existing = lines[header + 1..table_end]
        .iter()
        .position(|line| is_line_of(line, key))
        .map(|at| header + 1 + at);
    if let Some(at) = existing {
        lines[at] = &line;
    } else {
        // After the table's last line, not after the blank lines that
        // separate it from the next one.
        let last = lines[header..table_end]
            .iter()
            .rposition(|line| !line.trim().is_empty())
            .map_or(header, |at| header + at);
        lines.insert(last + 1, &line);
    }
    Ok(lines.join("\n") + "\n")
}

/// `text` without the line of `key` in its `[project]` table, if it had
/// one.
pub(super) fn without_project_key(text: &str, key: &str) -> String {
    let lines: Vec<&str> = text.lines().collect();
    let Some(header) = lines.iter().position(|line| line.trim() == PROJECT_HEADER) else {
        return text.to_owned();
    };
    let table_end = table_end(&lines, header);
    let kept: Vec<&str> = lines
        .iter()
        .enumerate()
        .filter(|&(at, line)| !(at > header && at < table_end && is_line_of(line, key)))
        .map(|(_, line)| *line)
        .collect();
    kept.join("\n") + "\n"
}

/// `text` with the table `header` holding `entries` (`key = value` lines):
/// in place of the one it had, or at its end; without it if `entries` is
/// empty. The rest of the file is kept as it was.
pub(super) fn with_table(text: &str, header: &str, entries: &[String]) -> String {
    let lines: Vec<&str> = text.lines().collect();
    let (before, after) = match lines.iter().position(|line| line.trim() == header) {
        Some(at) => (&lines[..at], &lines[table_end(&lines, at)..]),
        None => (&lines[..], &[][..]),
    };
    let mut new_text = before.join("\n").trim_end().to_owned();
    if !entries.is_empty() {
        new_text.push_str("\n\n");
        new_text.push_str(header);
        for entry in entries {
            new_text.push('\n');
            new_text.push_str(entry);
        }
    }
    let rest = after.join("\n");
    if !rest.trim().is_empty() {
        new_text.push_str("\n\n");
        new_text.push_str(rest.trim_start());
    }
    new_text.push('\n');
    new_text
}

/// Where the table whose header is the line `header` of `lines` ends: at
/// the next header, or at the end.
fn table_end(lines: &[&str], header: usize) -> usize {
    lines[header + 1..]
        .iter()
        .position(|line| line.trim_start().starts_with('['))
        .map_or(lines.len(), |end| header + 1 + end)
}

fn is_line_of(line: &str, key: &str) -> bool {
    line.split_once('=')
        .is_some_and(|(written, _)| written.trim() == key)
}

pub(super) fn invalid(message: String) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}
