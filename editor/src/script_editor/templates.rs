//! Ready-made StarScript scripts a project can start from: characters
//! that move with physics, in a platform game, seen from
//! above, in 3D or through their own eyes.
//!
//! Each one is copied into the project under the name the user gives it,
//! so it is the project's own to change, as a new script is.

use crate::project::{
    CHARACTER_ACTIONS, FIRST_PERSON_ACTIONS, MOVEMENT_ACTIONS, PLATFORM_ACTIONS, ProjectDimension,
    TemplateAction,
};

/// A ready-made script.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ScriptTemplate {
    Platformer2D,
    TopDown2D,
    Character3D,
    FirstPerson3D,
}

impl ScriptTemplate {
    /// Every template, in the order the menu lists them.
    pub(crate) const ALL: [Self; 4] = [
        Self::Platformer2D,
        Self::TopDown2D,
        Self::Character3D,
        Self::FirstPerson3D,
    ];

    /// The templates that fit a project of `dimension`.
    pub(crate) fn of(dimension: ProjectDimension) -> impl Iterator<Item = Self> {
        Self::ALL
            .into_iter()
            .filter(move |template| template.dimension() == dimension)
    }

    /// The name of its class, which a copy keeps until the user changes it.
    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::Platformer2D => "Platformer2D",
            Self::TopDown2D => "TopDown2D",
            Self::Character3D => "Character3D",
            Self::FirstPerson3D => "FirstPerson3D",
        }
    }

    /// The kind of project it is made for.
    const fn dimension(self) -> ProjectDimension {
        match self {
            Self::Platformer2D | Self::TopDown2D => ProjectDimension::TwoD,
            Self::Character3D | Self::FirstPerson3D => ProjectDimension::ThreeD,
        }
    }

    /// The input actions it reads, with the bindings they get if the
    /// project does not have them yet.
    pub(crate) const fn actions(self) -> &'static [TemplateAction] {
        match self {
            Self::Platformer2D => &PLATFORM_ACTIONS,
            Self::TopDown2D => &MOVEMENT_ACTIONS,
            Self::Character3D => &CHARACTER_ACTIONS,
            Self::FirstPerson3D => &FIRST_PERSON_ACTIONS,
        }
    }

    const fn source(self) -> &'static str {
        match self {
            Self::Platformer2D => include_str!("../../templates/scripts/Platformer2D.star"),
            Self::TopDown2D => include_str!("../../templates/scripts/TopDown2D.star"),
            Self::Character3D => include_str!("../../templates/scripts/Character3D.star"),
            Self::FirstPerson3D => include_str!("../../templates/scripts/FirstPerson3D.star"),
        }
    }

    /// The text of a copy whose class is called `class`: the template's
    /// class declaration and the name its `init` gives the node take it.
    pub(crate) fn text(self, class: &str) -> String {
        let name = self.name();
        self.source()
            .replacen(&format!("class {name} "), &format!("class {class} "), 1)
            .replacen(
                &format!("super.init(\"{name}\")"),
                &format!("super.init(\"{class}\")"),
                1,
            )
    }
}

#[cfg(test)]
mod tests {
    use star_script::{GameSettings, InputAction};

    use super::*;

    /// The settings of a game that has every action the templates read.
    fn settings() -> GameSettings {
        let actions = ScriptTemplate::ALL
            .iter()
            .flat_map(|template| template.actions())
            .map(|(name, bindings)| InputAction {
                name: (*name).to_owned(),
                bindings: bindings.iter().map(|&binding| binding.to_owned()).collect(),
            })
            .collect();
        GameSettings {
            actions,
            main_scene: None,
            ..Default::default()
        }
    }

    #[test]
    fn every_template_compiles() {
        for template in ScriptTemplate::ALL {
            let text = template.text("Copy");
            if let Err(errors) = star_script::check_source_with(&text, &settings()) {
                panic!("{template:?}\n{text}\n{errors:?}");
            }
        }
    }

    /// The conformance programs, which compiled and interpreted runs
    /// compare.
    const PROGRAMS: &str = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../crates/star_script/tests/programs"
    );

    /// Each template has a conformance program that starts with it as it
    /// is, so both ways of running StarScript run it, and declares the
    /// actions it reads.
    #[test]
    fn every_template_has_its_conformance_program() {
        let mut failures = Vec::new();
        for template in ScriptTemplate::ALL {
            let program = format!("{PROGRAMS}/script_{}", template.name().to_lowercase());
            let source = std::fs::read_to_string(format!("{program}.star")).unwrap_or_default();
            if !source.starts_with(template.source()) {
                failures.push(format!("{program}.star must start with {template:?}"));
            }
            let declared =
                std::fs::read_to_string(format!("{program}.actions")).unwrap_or_default();
            let declared: Vec<&str> = declared.lines().collect();
            let read: Vec<&str> = template.actions().iter().map(|(name, _)| *name).collect();
            if declared != read {
                failures.push(format!("{program}.actions must list {read:?}"));
            }
        }
        assert!(failures.is_empty(), "\n{}", failures.join("\n\n"));
    }

    #[test]
    fn copies_take_the_name_they_are_given() {
        let text = ScriptTemplate::Platformer2D.text("Hero");

        assert!(text.contains("class Hero extends Node {"), "{text}");
        assert!(text.contains("super.init(\"Hero\")"), "{text}");
        assert!(!text.contains("class Platformer2D"), "{text}");
    }

    #[test]
    fn projects_get_the_templates_of_their_dimension() {
        let two_d: Vec<_> = ScriptTemplate::of(ProjectDimension::TwoD).collect();
        let three_d: Vec<_> = ScriptTemplate::of(ProjectDimension::ThreeD).collect();

        assert_eq!(
            two_d,
            [ScriptTemplate::Platformer2D, ScriptTemplate::TopDown2D]
        );
        assert_eq!(
            three_d,
            [ScriptTemplate::Character3D, ScriptTemplate::FirstPerson3D]
        );
    }

    #[test]
    fn the_platformer_reads_a_jump() {
        let actions: Vec<_> = ScriptTemplate::Platformer2D
            .actions()
            .iter()
            .map(|(name, _)| *name)
            .collect();

        assert_eq!(actions, ["left", "right", "jump"]);
    }
}
