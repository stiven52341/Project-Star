//! “Create > Player”: a node ready to play, built as the class of one of
//! the movement scripts, with its body, a stand-in for how it looks and the
//! camera the game is seen from.

use star_engine::prelude::{Quat, Transform3D, Vec2, Vec3};
use star_engine::star_assets::{AssetPath, BuiltinImage};
use star_engine::star_render::MeshShape;
use star_engine::star_scene::{Camera2dNode, Camera3dNode, CameraOrbit, NodeOutline};

use super::components::{BodyTemplate, NodeTemplate, new_mesh, new_node, sprite_of};
use super::{TreeEditor, bone_end, first_free_name, place_at_bone_end, stop_being_main};
use crate::project::ProjectDimension;
use crate::script_editor::ScriptTemplate;
use crate::texts;

/// The size of what stands for a 2D player: its capsule's.
const LOOK_SIZE_2D: Vec2 = Vec2::new(0.5, 1.0);
/// The size of what stands for a 3D player: as tall as its capsule and
/// wider than deep, so the side it faces is seen.
const LOOK_SIZE_3D: Vec3 = Vec3::new(0.8, 2.0, 0.5);
/// How much of the world a 2D player's camera shows from bottom to top.
const VIEW_HEIGHT: f32 = 10.0;
/// How high over a 3D player's middle its eyes are, and its orbiting camera
/// looks, as its script has it.
const EYE_HEIGHT: f32 = 0.7;
/// How far down an orbiting camera starts looking, in radians, as its
/// script has it.
const ORBIT_PITCH: f32 = -0.3;

/// A player asked for in the tree's menu: its script has to be in the
/// project before its node can be made.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct AskedPlayer {
    /// The position of the node it goes under.
    pub(crate) parent: usize,
    /// The script that moves it.
    pub(crate) template: ScriptTemplate,
}

impl TreeEditor<'_> {
    /// Adds the player asked for, built as `class`, and selects it. The game
    /// is seen from its camera unless the scene has a main one already.
    pub(super) fn add_player(&mut self, player: AskedPlayer, class: String) -> bool {
        // Games follow the first node with a name, so no other can have it.
        let nodes = self.outline.nodes();
        let name = first_free_name(texts::current().player, nodes.len(), |name| {
            nodes.iter().any(|node| node.name == name)
        });
        let has_camera = self.outline.main_camera().is_some();
        let mut node =
            NodeTemplate::Body(BodyTemplate::Character).build(name.clone(), self.dimension, &[]);
        node.class = Some(class);
        if let Some(end) = nodes.get(player.parent).and_then(bone_end) {
            place_at_bone_end(&mut node, end);
        }
        let index = match self.outline.add_node(player.parent, node) {
            Ok(index) => index,
            Err(error) => {
                log::warn!("{error}");
                return false;
            }
        };
        let parts = [
            look(player.template),
            camera(player.template, name, has_camera),
        ];
        for part in parts.into_iter().flatten() {
            if let Err(error) = self.outline.add_node(index, part) {
                log::warn!("{error}");
            }
        }
        *self.selected = Some(index);
        true
    }
}

/// What stands for how the player of `template` looks, until the user puts
/// its image or model: nothing for one seen through its own eyes.
fn look(template: ScriptTemplate) -> Option<NodeOutline> {
    let name = texts::current().player_look.to_owned();
    match template {
        ScriptTemplate::Platformer2D | ScriptTemplate::TopDown2D => {
            let square = AssetPath::new(BuiltinImage::Square.path()).ok()?;
            let mut node = new_node(name, ProjectDimension::TwoD);
            node.sprite = Some(sprite_of(square, LOOK_SIZE_2D));
            Some(node)
        }
        ScriptTemplate::Character3D => {
            let mut node = new_node(name, ProjectDimension::ThreeD);
            let mut mesh = new_mesh();
            mesh.shape = MeshShape::Cube { size: LOOK_SIZE_3D };
            node.mesh = Some(mesh);
            Some(node)
        }
        ScriptTemplate::FirstPerson3D => None,
    }
}

/// The camera of the player of `template`, called `player`. One seen
/// through its own eyes always has it, since it turns it; the others only
/// if the scene does not have a main camera (`has_camera`).
fn camera(template: ScriptTemplate, player: String, has_camera: bool) -> Option<NodeOutline> {
    let is_first_person = template == ScriptTemplate::FirstPerson3D;
    if has_camera && !is_first_person {
        return None;
    }
    let texts = texts::current();
    let mut node = match template {
        ScriptTemplate::Platformer2D | ScriptTemplate::TopDown2D => {
            let mut node = new_node(texts.camera_2d.to_owned(), ProjectDimension::TwoD);
            node.camera = Some(Camera2dNode {
                view_height: VIEW_HEIGHT,
                main: true,
                ..Camera2dNode::default()
            });
            node
        }
        ScriptTemplate::Character3D | ScriptTemplate::FirstPerson3D => {
            let mut node = new_node(texts.camera_3d.to_owned(), ProjectDimension::ThreeD);
            let mut camera = Camera3dNode {
                main: true,
                ..Camera3dNode::default()
            };
            let looked_at = Vec3::new(0.0, EYE_HEIGHT, 0.0);
            let mut place = Transform3D::from_position(looked_at);
            if !is_first_person {
                camera.orbit = CameraOrbit {
                    target: player,
                    offset: looked_at,
                    ..CameraOrbit::default()
                };
                // Where the game puts it, so the editor shows it there too.
                let turn = Quat::from_rotation_x(ORBIT_PITCH);
                let away = turn.rotate(Vec3::new(0.0, 0.0, camera.orbit.distance));
                place = Transform3D::from_position(looked_at + away).with_rotation(turn);
            }
            node.camera_3d = Some(camera);
            node.transform_3d = Some(place);
            node
        }
    };
    if has_camera {
        stop_being_main(&mut node);
    }
    Some(node)
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use star_engine::star_scene::SceneOutline;

    use super::*;

    const SCENE: &str = "format = 1\n[[node]]\nname = \"Root\"\n";
    const SCENE_WITH_CAMERA: &str = "format = 1\n[[node]]\nname = \"Root\"\n\
         [[node]]\nname = \"Fixed\"\nparent = 0\n[node.camera_3d]\nmain = true\n";

    /// `scene` after adding the players of `templates` under its root, and
    /// the node selected.
    fn with_players(scene: &str, templates: &[ScriptTemplate]) -> (SceneOutline, Option<usize>) {
        let mut outline = SceneOutline::from_text(scene).unwrap();
        let mut selected = None;
        for &template in templates {
            let mut editor = TreeEditor {
                outline: &mut outline,
                selected: &mut selected,
                dimension: template.dimension(),
                assets: Path::new(""),
            };
            let player = AskedPlayer {
                parent: 0,
                template,
            };
            assert!(editor.add_player(player, template.name().to_owned()));
        }
        (outline, selected)
    }

    #[test]
    fn players_are_seen_as_they_are_and_can_be_saved() {
        for template in ScriptTemplate::ALL {
            let (outline, selected) = with_players(SCENE, &[template]);
            let nodes = outline.nodes();
            let player = &nodes[1];

            assert_eq!(selected, Some(1), "{template:?}");
            assert_eq!(player.class.as_deref(), Some(template.name()));
            assert!(player.body.is_some() || player.body_3d.is_some());
            assert!(nodes[2..].iter().all(|part| part.parent == Some(1)));
            let main = outline.main_camera().expect("the player's camera");
            assert_eq!(nodes[main].parent, Some(1), "{template:?}");
            let saved = outline.to_text().unwrap();
            assert_eq!(
                SceneOutline::from_text(&saved).unwrap().nodes().len(),
                nodes.len(),
                "{saved}"
            );
        }
    }

    #[test]
    fn the_scene_keeps_its_main_camera() {
        let (third, _) = with_players(SCENE_WITH_CAMERA, &[ScriptTemplate::Character3D]);
        let (first, _) = with_players(SCENE_WITH_CAMERA, &[ScriptTemplate::FirstPerson3D]);

        assert_eq!(third.main_camera(), Some(1));
        assert!(
            third.nodes()[2..]
                .iter()
                .all(|node| node.camera_3d.is_none())
        );
        // Its eyes turn with it, though the game is not seen from them.
        assert_eq!(first.main_camera(), Some(1));
        assert!(
            first.nodes()[3]
                .camera_3d
                .as_ref()
                .is_some_and(|camera| !camera.main)
        );
    }

    #[test]
    fn the_orbiting_camera_follows_its_own_player() {
        let taken = format!(
            "{SCENE}[[node]]\nname = \"{}\"\nparent = 0\n",
            texts::current().player
        );
        let (outline, selected) = with_players(&taken, &[ScriptTemplate::Character3D]);

        let nodes = outline.nodes();
        let player = &nodes[selected.unwrap()].name;
        let camera = nodes[outline.main_camera().unwrap()]
            .camera_3d
            .as_ref()
            .unwrap();
        assert_eq!(player, &format!("{}2", texts::current().player));
        assert_eq!(&camera.orbit.target, player);
    }
}
