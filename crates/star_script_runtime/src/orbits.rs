//! 3D cameras that turn around the node they follow (decision 101).

use crate::cameras::{distance_left, target};
use crate::input;
use crate::node_classes::Camera3dFields;
use crate::nodes::{self, Host};

/// The steepest pitch a camera follows with, almost straight up or down:
/// looking straight along the vertical, no side of the view is its top.
const STEEPEST_PITCH: f32 = 1.55;

/// Turns `camera` as its actions and the captured mouse say and places it `distance` away from
/// what it follows, which it looks at. The first time it goes there at once.
///
/// Its own `pitch` and `yaw` are how it is turned, so scripts read and set
/// them, and one carried by a node turns with it.
pub(crate) fn follow<H: Host>(root: &H::Node, camera: &H::Camera3D, delta: f32) {
    let node = H::camera_3d_node(camera);
    let look = H::camera_3d(camera);
    let distance = look.distance.get().max(0.0);
    let Some(target) = look.follow.read(|name| target::<H>(root, &node, name)) else {
        // It goes on from wherever it is when it follows again.
        if look.looked_at.get().is_some()
            && let Some(backward) = nodes::global_backward::<H>(&node)
        {
            let place = nodes::global_position::<H>(&node);
            look.looked_at.set(Some(along(place, backward, -distance)));
        }
        return;
    };
    turn::<H>(&node, look, delta);
    let Some(backward) = nodes::global_backward::<H>(&node) else {
        return;
    };
    let [x, y, z] = nodes::global_position::<H>(&target);
    let goal = [
        x + look.follow_x.get(),
        y + look.follow_y.get(),
        z + look.follow_z.get(),
    ];
    let left = distance_left(look.smoothing.get(), delta);
    let from = look.looked_at.get().unwrap_or(goal);
    let seen = [0, 1, 2].map(|axis| goal[axis] + (from[axis] - goal[axis]) * left);
    look.looked_at.set(Some(seen));
    nodes::set_global_position_3d::<H>(&node, along(seen, backward, distance));
}

/// Turns the camera `node` for `delta` seconds with the actions of `look`,
/// and as far as the captured mouse moved in the frame, and keeps its pitch between its stops.
fn turn<H: Host>(node: &H::Node, look: &Camera3dFields, delta: f32) {
    let Some(node_3d) = H::as_node_3d(node) else {
        return;
    };
    let turned = H::node_3d(&node_3d);
    let held = leaning(look);
    let moved = captured_motion();
    let [right, up] = [0, 1].map(|axis| {
        held[axis] * look.turn_speed.get() * delta + moved[axis] * look.mouse_sensitivity.get()
    });
    turned.yaw.set(turned.yaw.get() - right);
    let pitch = (turned.pitch.get() + up)
        .max(look.min_pitch.get())
        .min(look.max_pitch.get())
        .clamp(-STEEPEST_PITCH, STEEPEST_PITCH);
    turned.pitch.set(pitch);
}

/// How far the mouse moved in the frame, to the right and up, if the game
/// has it captured: a free one is for pointing.
fn captured_motion() -> [f32; 2] {
    if input::is_mouse_captured() {
        input::mouse_motion()
    } else {
        [0.0, 0.0]
    }
}

/// How much the actions of `look` turn it to the right and up, from -1 to 1.
fn leaning(look: &Camera3dFields) -> [f32; 2] {
    look.left_action.read(|left| {
        look.right_action.read(|right| {
            look.up_action.read(|up| {
                look.down_action
                    .read(|down| input::vector(left, right, up, down))
            })
        })
    })
}

/// The point `distance` away from `point` along `direction`.
fn along(point: [f32; 3], direction: [f32; 3], distance: f32) -> [f32; 3] {
    [0, 1, 2].map(|axis| point[axis] + direction[axis] * distance)
}

#[cfg(test)]
mod tests {
    use std::f32::consts::FRAC_PI_2;
    use std::rc::Rc;

    use super::*;
    use crate::cameras;
    use crate::input::ActionState;
    use crate::test_host::{TestHost, TestNode};

    const RIGHT: usize = 1;
    const UP: usize = 2;
    const DOWN: usize = 3;

    /// A tree with a hero at `(4, 2, 1)` and a camera 5 units from it.
    struct Stage {
        root: Rc<TestNode>,
        hero: Rc<TestNode>,
        eye: Rc<TestNode>,
    }

    impl Stage {
        fn new() -> Self {
            input::capture_mouse(false);
            input::set_mouse_motion([0.0, 0.0]);
            input::declare_actions(&["look_left", "look_right", "look_up", "look_down"]);
            let root = Rc::new(TestNode::new("Game"));
            let hero = Rc::new(TestNode::new_3d("Hero"));
            let eye = Rc::new(TestNode {
                camera_3d: Some(Camera3dFields::new()),
                ..TestNode::new_3d("Eye")
            });
            nodes::add_child::<TestHost>(&root, Rc::clone(&eye));
            nodes::add_child::<TestHost>(&root, Rc::clone(&hero));
            let stage = Self { root, hero, eye };
            stage.look().follow.set("Hero".to_owned());
            stage.put_hero([4.0, 2.0, 1.0]);
            stage
        }

        fn look(&self) -> &Camera3dFields {
            self.eye.camera_3d.as_ref().expect("a 3D camera")
        }

        fn put_hero(&self, place: [f32; 3]) {
            nodes::set_global_position_3d::<TestHost>(&self.hero, place);
        }

        fn step(&self, delta: f32) {
            cameras::follow::<TestHost>(&self.root, delta, None, &mut Vec::new());
        }

        #[track_caller]
        fn assert_eye_at(&self, expected: [f32; 3]) {
            let seen = nodes::global_position::<TestHost>(&self.eye);
            assert!(
                seen.iter()
                    .zip(expected)
                    .all(|(seen, expected)| (seen - expected).abs() < 1e-4),
                "{seen:?} is not {expected:?}"
            );
        }
    }

    fn hold(action: usize, strength: f32) {
        let state = ActionState {
            is_down: true,
            strength,
            ..ActionState::default()
        };
        input::set_action_state(action, state);
    }

    #[test]
    fn the_camera_stays_at_its_distance_looking_at_the_node() {
        let stage = Stage::new();
        stage.look().follow_y.set(1.5);
        stage.step(0.1);
        stage.assert_eye_at([4.0, 3.5, 6.0]);

        stage.look().distance.set(2.0);
        stage.eye.node_3d.yaw.set(FRAC_PI_2);
        stage.put_hero([0.0; 3]);
        stage.step(0.1);

        stage.assert_eye_at([2.0, 1.5, 0.0]);
    }

    #[test]
    fn looking_right_takes_the_camera_to_the_left_of_the_node() {
        let stage = Stage::new();
        stage.put_hero([0.0; 3]);
        stage.look().turn_speed.set(FRAC_PI_2);
        hold(RIGHT, 0.5);

        stage.step(1.0);
        stage.step(1.0);

        assert!((stage.eye.node_3d.yaw.get() + FRAC_PI_2).abs() < 1e-5);
        stage.assert_eye_at([-5.0, 0.0, 0.0]);
    }

    #[test]
    fn looking_up_and_down_stops_at_its_pitches() {
        let stage = Stage::new();
        stage.look().min_pitch.set(-1.0);
        stage.look().max_pitch.set(0.25);

        hold(UP, 1.0);
        stage.step(10.0);
        assert_eq!(stage.eye.node_3d.pitch.get().to_bits(), 0.25_f32.to_bits());

        hold(UP, 0.0);
        hold(DOWN, 1.0);
        stage.step(0.2);
        assert!((stage.eye.node_3d.pitch.get() + 0.25).abs() < 1e-5);
        stage.step(10.0);
        assert_eq!(
            stage.eye.node_3d.pitch.get().to_bits(),
            (-1.0_f32).to_bits()
        );
    }

    #[test]
    fn the_mouse_turns_it_the_same_at_any_frame_rate_once_captured() {
        let stage = Stage::new();
        stage.look().mouse_sensitivity.set(0.01);
        input::set_mouse_motion([20.0, 10.0]);
        let turned = || {
            let angles = &stage.eye.node_3d;
            [angles.yaw.get(), angles.pitch.get()]
        };

        stage.step(0.1);
        assert_eq!(turned(), [0.0, 0.0]);

        input::capture_mouse(true);
        stage.step(0.1);
        stage.step(0.5);

        let [yaw, pitch] = turned();
        assert!((yaw + 0.4).abs() < 1e-5 && (pitch - 0.2).abs() < 1e-5);
    }

    #[test]
    fn it_never_looks_straight_down() {
        let stage = Stage::new();
        stage.look().min_pitch.set(-9.0);
        stage.eye.node_3d.pitch.set(-FRAC_PI_2);

        stage.step(0.1);

        assert_eq!(
            stage.eye.node_3d.pitch.get().to_bits(),
            (-STEEPEST_PITCH).to_bits()
        );
    }

    #[test]
    fn other_actions_can_turn_it() {
        let stage = Stage::new();
        input::declare_actions(&["orbit"]);
        hold(0, 1.0);
        stage.look().turn_speed.set(1.0);
        stage.step(0.5);
        assert_eq!(stage.eye.node_3d.yaw.get().to_bits(), 0.0_f32.to_bits());

        stage.look().left_action.set("orbit".to_owned());
        stage.step(0.5);

        assert!((stage.eye.node_3d.yaw.get() - 0.5).abs() < 1e-5);
    }

    #[test]
    fn a_smooth_camera_starts_with_the_node_and_then_trails_it() {
        let stage = Stage::new();
        stage.look().smoothing.set(0.5);
        stage.step(0.1);
        stage.assert_eye_at([4.0, 2.0, 6.0]);

        stage.put_hero([14.0, 2.0, 1.0]);
        stage.step(0.5);

        stage.assert_eye_at([14.0 - 10.0 * (-1.0_f32).exp(), 2.0, 6.0]);
    }

    #[test]
    fn a_camera_carried_by_a_node_turns_with_it() {
        let stage = Stage::new();
        nodes::add_child::<TestHost>(&stage.hero, Rc::clone(&stage.eye));
        stage.hero.node_3d.yaw.set(FRAC_PI_2);
        stage.hero.node.scale_x.set(2.0);

        stage.step(0.1);

        stage.assert_eye_at([9.0, 2.0, 1.0]);
    }

    #[test]
    fn a_camera_that_follows_nothing_neither_moves_nor_turns() {
        for name in ["", "Nobody", "Eye"] {
            let stage = Stage::new();
            stage.look().follow.set(name.to_owned());
            stage.eye.node.x.set(7.0);
            hold(RIGHT, 1.0);

            stage.step(0.1);

            stage.assert_eye_at([7.0, 0.0, 0.0]);
            assert_eq!(stage.eye.node_3d.yaw.get().to_bits(), 0.0_f32.to_bits());
        }
    }

    #[test]
    fn following_again_goes_on_from_where_the_camera_was_taken() {
        let stage = Stage::new();
        stage.look().smoothing.set(0.5);
        stage.step(0.1);
        stage.look().follow.set(String::new());
        stage.eye.node.x.set(24.0);
        stage.step(0.1);

        stage.look().follow.set("Hero".to_owned());
        stage.step(0.5);

        stage.assert_eye_at([4.0 + 20.0 * (-1.0_f32).exp(), 2.0, 6.0]);
    }

    #[test]
    fn a_distance_without_a_size_is_none() {
        for distance in [-3.0, f32::NAN] {
            let stage = Stage::new();
            stage.look().distance.set(distance);

            stage.step(0.1);

            stage.assert_eye_at([4.0, 2.0, 1.0]);
        }
    }
}
