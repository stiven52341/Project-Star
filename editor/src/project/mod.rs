//! Game projects: their settings and how they are created and opened.

mod adapt;
mod aspect;
mod asset_kinds;
mod creation;
mod dimension;
mod input_actions;
mod main_scene;
mod manifest;
mod name;
mod opening;
mod project_table;
mod settings;
mod shadows;
mod show_fps;
mod sound_groups;
#[cfg(test)]
mod test_support;

pub(crate) use adapt::{read_adapt, set_adapt};
pub(crate) use aspect::{read_aspect, set_aspect};
pub(crate) use asset_kinds::{
    BLUEPRINT_EXTENSION, FRAMES_EXTENSION, KEYFRAMES_EXTENSION, RUST_EXTENSION, SCENE_EXTENSION,
    SCRIPT_EXTENSION, STATES_EXTENSION,
};
pub(crate) use creation::{
    ASSETS_DIRECTORY, CreateProjectError, create_project, default_projects_location,
    project_directory,
};
pub(crate) use dimension::ProjectDimension;
pub(crate) use input_actions::{
    CHARACTER_ACTIONS, FIRST_PERSON_ACTIONS, LOOK_ACTIONS, MOVEMENT_ACTIONS, PLATFORM_ACTIONS,
    TemplateAction, add_actions_read_by, read_action_names,
};
pub(crate) use main_scene::{read_main_scene, set_main_scene};
pub(crate) use manifest::MANIFEST_FILE_NAME;
pub(crate) use name::{MAX_NAME_LENGTH, ProjectNameError};
pub(crate) use opening::{OpenProjectError, Project, open_project};
pub(crate) use settings::{ProjectSettings, ProjectSettingsError};
pub(crate) use shadows::{read_shadows, set_shadows};
pub(crate) use show_fps::{read_show_fps, set_show_fps};
pub(crate) use sound_groups::{read_sound_groups, set_sound_groups};
#[cfg(test)]
pub(crate) use test_support::TestDirectory;
