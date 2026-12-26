//! The inspector's rows of cameras: what they show, what they follow and,
//! in 2D, what their view never goes past.

use std::collections::BTreeSet;
use std::ops::RangeInclusive;
use std::path::Path;

use eframe::egui;
use star_engine::prelude::{GlobalTransform2D, Vec2};
use star_engine::star_scene::{
    Camera2dNode, Camera3dNode, CameraFollow, CameraLimits, CameraOrbit, CameraProjection,
    NodeOutline,
};

use super::camera_profiles::CameraProfile;
use super::drawing::places;
use super::fields::{
    MIN_SIZE, action_menu_row, angle_from_row, angle_slider_row, checkbox_hint_row, choice_row,
    extent2_row, following_choice_row, number_from_row, optional_number_row, vec2_row, vec3_row,
};
use super::key_buttons::{KeyButtons, keyed};
use super::properties::{NodeContext, optional_section};
use super::subtree;
use crate::project::{LOOK_ACTIONS, add_actions_read_by, read_action_names};
use crate::texts;

/// The pitches a 3D camera can follow with, in degrees: straight up and
/// down its view has no top, and games stop short of them.
const STEEPEST_PITCH_DEGREES: f32 = 88.0;
/// How many degrees a second the turning speed changes per pixel dragged.
const TURN_SPEED_DRAG: f32 = 1.0;
/// How many degrees the mouse's sensitivity changes per pixel dragged: it
/// is a small part of one.
const SENSITIVITY_DRAG: f32 = 0.002;
/// How far from the camera a limit starts when it is added, in heights of
/// its view: out of the view of any usual screen.
const NEW_LIMIT_REACH: f32 = 2.0;

/// What a camera of a scene has around it.
#[derive(Debug, Default, PartialEq)]
pub(super) struct CameraSurroundings {
    /// The names of the nodes it can follow.
    followable: BTreeSet<String>,
    /// Where it is in the world, seen in 2D.
    position: Vec2,
}

impl CameraSurroundings {
    /// What the node at `index` of `nodes` has around it, if it is a camera.
    ///
    /// Games follow the first node with a name and never the camera itself
    /// nor what it carries, so names it shares with them are left out.
    pub(super) fn of(nodes: &[NodeOutline], index: usize) -> Self {
        let is_camera = nodes
            .get(index)
            .is_some_and(|node| node.camera.is_some() || node.camera_3d.is_some());
        if !is_camera {
            return Self::default();
        }
        let mut followable: BTreeSet<String> = nodes.iter().map(|node| node.name.clone()).collect();
        for carried in subtree(nodes, index) {
            if let Some(node) = nodes.get(carried) {
                followable.remove(&node.name);
            }
        }
        followable.remove("");
        let position = places(nodes)
            .get(index)
            .and_then(|place| place.flat)
            .map_or(Vec2::ZERO, |global| {
                GlobalTransform2D::from_affine(global).position()
            });
        Self {
            followable,
            position,
        }
    }
}

/// The node the 3D camera of `node` turns around, if it follows one.
pub(super) fn orbited(node: &NodeOutline) -> Option<&CameraOrbit> {
    node.camera_3d
        .as_ref()
        .map(|camera| &camera.orbit)
        .filter(|orbit| !orbit.target.is_empty())
}

/// Adds to the project of the `assets` folder the `look_` actions `orbit`
/// reads, if it lacks them, so the camera turns with no more to set up.
pub(super) fn add_look_actions(assets: &Path, orbit: &CameraOrbit) {
    let read = [
        &orbit.left_action,
        &orbit.right_action,
        &orbit.up_action,
        &orbit.down_action,
    ];
    let actions: Vec<_> = LOOK_ACTIONS
        .into_iter()
        .filter(|(name, _)| read.iter().any(|action| action == name))
        .collect();
    add_actions_read_by(assets, "the camera", &actions);
}

/// The narrowest and widest fields of view a 3D camera can be given, in
/// degrees: scene files take anything between 0 and 180.
const FIELD_OF_VIEW_DEGREES: RangeInclusive<f32> = 1.0..=179.0;
/// The ways an oblique camera can draw depth, in degrees from the right
/// towards the top: any way around.
const OBLIQUE_ANGLE_DEGREES: RangeInclusive<f32> = -180.0..=180.0;

/// The rows of a 2D camera: what it shows, what it follows and what its
/// view never goes past.
pub(super) fn edit_camera_2d(
    ui: &mut egui::Ui,
    camera: &mut Camera2dNode,
    surroundings: &CameraSurroundings,
    keys: Option<&KeyButtons>,
) -> bool {
    let texts = texts::current();
    number_from_row(
        ui,
        keyed(keys, texts.view_height, &["view_height"]),
        &mut camera.view_height,
        MIN_SIZE,
    ) | checkbox_hint_row(
        ui,
        texts.main_camera,
        &mut camera.main,
        texts.main_camera_hint,
    ) | edit_follow(ui, &mut camera.follow, surroundings)
        | edit_limits(
            ui,
            &mut camera.limits,
            surroundings.position,
            camera.view_height,
        )
}

/// The section of a 3D camera; a profile picked in it turns the node too.
pub(super) fn camera_3d_section(
    ui: &mut egui::Ui,
    node: &mut NodeOutline,
    context: &NodeContext<'_>,
) -> bool {
    let texts = texts::current();
    let mut profile = None;
    let mut changed = optional_section(ui, texts.camera_3d, &mut node.camera_3d, |ui, camera| {
        let (edited, picked) = edit_camera_3d(ui, camera, context);
        profile = picked;
        edited
    });
    if let (Some(profile), Some(camera)) = (profile, &mut node.camera_3d) {
        profile.apply(camera, node.transform_3d.as_mut());
        changed = true;
    }
    changed
}

/// The camera's projection and the fields it uses, whether it is the main
/// one, and the profile picked to give it, if any. Returns whether it
/// changed, and that profile.
fn edit_camera_3d(
    ui: &mut egui::Ui,
    camera: &mut Camera3dNode,
    context: &NodeContext<'_>,
) -> (bool, Option<CameraProfile>) {
    let keys = context.keys;
    let texts = texts::current();
    let profiles = CameraProfile::ALL.map(|profile| {
        (
            profile,
            texts.camera_profile_name(profile),
            texts.camera_profile_hint(profile),
        )
    });
    let profile = action_menu_row(
        ui,
        texts.camera_profile(),
        texts.camera_profile_prompt(),
        &profiles,
    );
    let projections =
        CameraProjection::ALL.map(|projection| (projection, texts.projection_name(projection)));
    let mut changed = choice_row(
        ui,
        keyed(keys, texts.projection(), &["projection"]),
        &mut camera.projection,
        &projections,
    );
    changed |= match camera.projection {
        CameraProjection::Perspective => angle_slider_row(
            ui,
            keyed(keys, texts.field_of_view, &["fov"]),
            &mut camera.fov,
            FIELD_OF_VIEW_DEGREES,
        ),
        CameraProjection::Orthographic | CameraProjection::Oblique => number_from_row(
            ui,
            keyed(keys, texts.view_size(), &["size"]),
            &mut camera.size,
            MIN_SIZE,
        ),
    };
    if camera.projection == CameraProjection::Oblique {
        changed |= angle_slider_row(
            ui,
            keyed(keys, texts.oblique_angle(), &["oblique_angle"]),
            &mut camera.oblique_angle,
            OBLIQUE_ANGLE_DEGREES,
        ) | number_from_row(
            ui,
            keyed(keys, texts.oblique_depth(), &["oblique_depth"]),
            &mut camera.oblique_depth,
            0.0,
        );
    }
    changed |= checkbox_hint_row(
        ui,
        texts.main_camera,
        &mut camera.main,
        texts.main_camera_hint,
    );
    changed |= edit_orbit(ui, &mut camera.orbit, context);
    (changed, profile)
}

/// The row that chooses the node a camera follows, or none. A name no node
/// of the scene has is kept: the game's code may create it.
fn target_row(
    ui: &mut egui::Ui,
    target: &mut String,
    surroundings: &CameraSurroundings,
    hint: &str,
) -> bool {
    let texts = texts::current();
    let current = target.clone();
    let missing = texts.node_not_in_scene(&current);
    let mut choices = vec![("", texts.follows_nothing())];
    if !current.is_empty() && !surroundings.followable.contains(&current) {
        choices.push((current.as_str(), missing.as_str()));
    }
    choices.extend(
        surroundings
            .followable
            .iter()
            .map(|name| (name.as_str(), name.as_str())),
    );
    let mut chosen = current.as_str();
    let changed = following_choice_row(ui, texts.camera_follow(), &mut chosen, &choices, hint);
    if changed {
        chosen.clone_into(target);
    }
    changed
}

/// What a 2D camera follows and how; how, only while it follows something.
fn edit_follow(
    ui: &mut egui::Ui,
    follow: &mut CameraFollow,
    surroundings: &CameraSurroundings,
) -> bool {
    let texts = texts::current();
    let changed = target_row(
        ui,
        &mut follow.target,
        surroundings,
        texts.camera_follow_hint(),
    );
    if follow.target.is_empty() {
        return changed;
    }
    changed
        | number_from_row(ui, texts.camera_smoothing(), &mut follow.smoothing, 0.0)
        | vec2_row(ui, texts.camera_follow_offset(), &mut follow.offset)
        | extent2_row(
            ui,
            texts.camera_dead_zone(),
            &mut follow.dead_zone,
            texts.camera_dead_zone_hint(),
        )
}

/// The limits of the view of a 2D camera at `position` that shows
/// `view_height`: each a checkbox, and its place once it has one.
fn edit_limits(
    ui: &mut egui::Ui,
    limits: &mut CameraLimits,
    position: Vec2,
    view_height: f32,
) -> bool {
    let texts = texts::current();
    let reach = view_height * NEW_LIMIT_REACH;
    let [left, right, bottom, top] = texts.camera_limits();
    limit_rows(
        ui,
        [left, right],
        [&mut limits.left, &mut limits.right],
        position.x,
        reach,
    ) | limit_rows(
        ui,
        [bottom, top],
        [&mut limits.bottom, &mut limits.top],
        position.y,
        reach,
    )
}

/// The rows, called `names`, of the limits on the two ends of an axis,
/// where the camera is at `center`.
fn limit_rows(
    ui: &mut egui::Ui,
    names: [&str; 2],
    [low, high]: [&mut Option<f32>; 2],
    center: f32,
    reach: f32,
) -> bool {
    let hint = texts::current().camera_limit_hint();
    let below = below(*high);
    let start = new_low_limit(center, reach, *high);
    let changed = optional_number_row(ui, names[0], low, start, below, hint);
    let above = above(*low);
    let start = new_high_limit(center, reach, *low);
    changed | optional_number_row(ui, names[1], high, start, above, hint)
}

/// Where the limit under `high` can be: scenes refuse limits that cross.
fn below(high: Option<f32>) -> RangeInclusive<f32> {
    f32::MIN..=high.map_or(f32::MAX, f32::next_down)
}

/// Where the limit over `low` can be.
fn above(low: Option<f32>) -> RangeInclusive<f32> {
    low.map_or(f32::MIN, f32::next_up)..=f32::MAX
}

/// Where a new limit under `high` starts: `reach` before the camera at
/// `center`, or before `high` if the camera is past it.
fn new_low_limit(center: f32, reach: f32, high: Option<f32>) -> f32 {
    let from = high.map_or(center, |high| center.min(high));
    (from - reach).min(*below(high).end())
}

/// Where a new limit over `low` starts, as [`new_low_limit`].
fn new_high_limit(center: f32, reach: f32, low: Option<f32>) -> f32 {
    let from = low.map_or(center, |low| center.max(low));
    (from + reach).max(*above(low).start())
}

/// What a 3D camera turns around and how; how, only while it follows
/// something.
fn edit_orbit(ui: &mut egui::Ui, orbit: &mut CameraOrbit, context: &NodeContext<'_>) -> bool {
    let texts = texts::current();
    let mut changed = target_row(
        ui,
        &mut orbit.target,
        context.camera,
        texts.camera_orbit_hint(),
    );
    if orbit.target.is_empty() {
        return changed;
    }
    changed |= number_from_row(ui, texts.camera_distance(), &mut orbit.distance, 0.0)
        | number_from_row(ui, texts.camera_smoothing(), &mut orbit.smoothing, 0.0)
        | vec3_row(ui, texts.camera_follow_offset(), &mut orbit.offset)
        | angle_from_row(
            ui,
            texts.camera_turn_speed(),
            &mut orbit.turn_speed,
            TURN_SPEED_DRAG,
            texts.camera_turn_speed_hint(),
        )
        | angle_from_row(
            ui,
            texts.camera_mouse_sensitivity(),
            &mut orbit.mouse_sensitivity,
            SENSITIVITY_DRAG,
            texts.camera_mouse_sensitivity_hint(),
        )
        | pitch_rows(ui, orbit);
    let [left, right, up, down] = texts.camera_look_actions();
    let project = context
        .animations
        .folder
        .parent()
        .unwrap_or(context.animations.folder);
    for (name, action) in [
        (left, &mut orbit.left_action),
        (right, &mut orbit.right_action),
        (up, &mut orbit.up_action),
        (down, &mut orbit.down_action),
    ] {
        changed |= action_row(ui, name, action, project);
    }
    changed
}

/// The least and greatest pitch of `orbit`, neither past the other.
fn pitch_rows(ui: &mut egui::Ui, orbit: &mut CameraOrbit) -> bool {
    let texts = texts::current();
    let most = orbit.max_pitch.to_degrees();
    let mut changed = angle_slider_row(
        ui,
        texts.camera_min_pitch(),
        &mut orbit.min_pitch,
        -STEEPEST_PITCH_DEGREES..=most.max(-STEEPEST_PITCH_DEGREES),
    );
    // Going through degrees may round it past the other one, which scenes
    // refuse.
    if changed {
        orbit.min_pitch = orbit.min_pitch.min(orbit.max_pitch);
    }
    let least = orbit.min_pitch.to_degrees();
    if angle_slider_row(
        ui,
        texts.camera_max_pitch(),
        &mut orbit.max_pitch,
        least.min(STEEPEST_PITCH_DEGREES)..=STEEPEST_PITCH_DEGREES,
    ) {
        orbit.max_pitch = orbit.max_pitch.max(orbit.min_pitch);
        changed = true;
    }
    changed
}

/// An input action, chosen among those of the `project` (read from its
/// `project.toml` only while the list is open).
fn action_row(ui: &mut egui::Ui, name: &str, action: &mut String, project: &Path) -> bool {
    ui.weak(name);
    let mut chosen = None;
    egui::ComboBox::from_id_salt(name)
        .selected_text(action.as_str())
        .show_ui(ui, |ui| {
            for other in read_action_names(project) {
                if ui.selectable_label(other == *action, &other).clicked() {
                    chosen = Some(other);
                }
            }
        });
    ui.end_row();
    match chosen {
        Some(new) if new != *action => {
            *action = new;
            true
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use star_engine::prelude::SceneOutline;

    use super::*;
    use crate::project::{MANIFEST_FILE_NAME, TestDirectory};

    fn surroundings(text: &str, index: usize) -> CameraSurroundings {
        let outline = SceneOutline::from_text(&format!("format = 1\n{text}")).unwrap();
        CameraSurroundings::of(outline.nodes(), index)
    }

    const LEVEL: &str = "[[node]]\nname = \"Level\"\nposition = [1.0, 0.0]\n\
        [[node]]\nname = \"Hero\"\nparent = 0\nposition = [0.0, 0.0]\n\
        [[node]]\nname = \"Eye\"\nparent = 1\nposition = [2.0, 3.0]\n[node.camera]\n\
        [[node]]\nname = \"Lamp\"\nparent = 2\n\
        [[node]]\nname = \"Lamp\"\nparent = 0\n";

    #[test]
    fn cameras_can_follow_any_node_they_do_not_carry() {
        let around = surroundings(LEVEL, 2);

        assert_eq!(
            around.followable.iter().collect::<Vec<_>>(),
            ["Hero", "Level"]
        );
        assert_eq!(around.position, Vec2::new(3.0, 3.0));
    }

    #[test]
    fn nodes_that_are_not_cameras_have_nothing_to_follow() {
        assert_eq!(surroundings(LEVEL, 1), CameraSurroundings::default());
    }

    #[test]
    fn new_limits_leave_the_camera_between_them() {
        assert_eq!(new_low_limit(1.0, 4.0, None), -3.0);
        assert_eq!(new_high_limit(1.0, 4.0, Some(-3.0)), 5.0);
    }

    #[test]
    fn limits_never_cross() {
        assert_eq!(new_low_limit(9.0, 4.0, Some(2.0)), -2.0);
        assert_eq!(new_high_limit(-9.0, 4.0, Some(2.0)), 6.0);
        assert!(*below(Some(2.0)).end() < 2.0);
        assert!(*above(Some(2.0)).start() > 2.0);
        // So far away that the reach is lost to rounding.
        assert!(new_low_limit(0.0, 1.0, Some(-1e30)) < -1e30);
        assert!(new_high_limit(0.0, 1.0, Some(1e30)) > 1e30);
    }

    #[test]
    fn showing_the_rows_changes_nothing() {
        let mut camera = Camera2dNode {
            follow: CameraFollow {
                target: "Made by code".to_owned(),
                dead_zone: Vec2::new(1.0, 0.0),
                ..CameraFollow::default()
            },
            limits: CameraLimits {
                left: Some(0.1),
                right: Some(0.1_f32.next_up()),
                ..CameraLimits::default()
            },
            ..Camera2dNode::default()
        };
        let mut orbit = CameraOrbit {
            min_pitch: 0.5,
            max_pitch: 0.5,
            ..CameraOrbit::default()
        };
        let before = (camera.clone(), orbit.clone());
        let mut changed = false;

        let context = egui::Context::default();
        let mut output = context.run_ui(egui::RawInput::default(), |ui| {
            egui::Grid::new("rows").show(ui, |ui| {
                changed |= edit_camera_2d(ui, &mut camera, &CameraSurroundings::default(), None);
                changed |= pitch_rows(ui, &mut orbit);
            });
        });
        output.textures_delta.clear();

        assert!(!changed);
        assert_eq!((camera, orbit), before);
    }

    #[test]
    fn projects_get_the_look_actions_their_camera_reads() {
        let project = TestDirectory::new("look_actions");
        let assets = project.path().join("assets");
        fs::create_dir_all(&assets).unwrap();
        fs::write(project.path().join(MANIFEST_FILE_NAME), "[project]\n").unwrap();
        let orbit = CameraOrbit {
            up_action: "tilt".to_owned(),
            ..CameraOrbit::default()
        };

        add_look_actions(&assets, &orbit);

        assert_eq!(
            read_action_names(project.path()),
            ["look_down", "look_left", "look_right"]
        );
    }
}
