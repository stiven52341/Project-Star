//! Cameras that follow a node of the game (decision 101).

use crate::nodes::{self, Host};

/// Moves every `Camera2D` of the tree of `root` that follows a node, once
/// everything else has moved in the frame, so none is a frame late.
/// `pending` is a reused list, left empty.
pub fn follow<H: Host>(root: &H::Node, delta: f32, pending: &mut Vec<H::Node>) {
    pending.push(root.clone());
    while let Some(node) = pending.pop() {
        if let Some(camera) = H::as_camera_2d(&node) {
            follow_2d::<H>(root, &camera, delta);
        }
        pending.extend(H::node(&node).children().iter().cloned());
    }
}

/// Moves `camera` towards what it follows. The first time it goes there at
/// once: a level does not start with the camera travelling to the player.
fn follow_2d<H: Host>(root: &H::Node, camera: &H::Camera2D, delta: f32) {
    let node = H::camera_2d_node(camera);
    let look = H::camera_2d(camera);
    let target = look.follow.read(|name| target::<H>(root, &node, name));
    let Some(target) = target else {
        // It goes on from wherever it is when it follows again.
        if look.followed_to.get().is_some() {
            look.followed_to.set(Some(place::<H>(&node)));
        }
        return;
    };
    let [x, y] = place::<H>(&target);
    let goal = [x + look.follow_x.get(), y + look.follow_y.get()];
    let left = distance_left(look.smoothing.get(), delta);
    // From where it was, not from where its parent took it meanwhile.
    let from = look.followed_to.get().unwrap_or(goal);
    let [x, y] = [0, 1].map(|axis| goal[axis] + (from[axis] - goal[axis]) * left);
    look.followed_to.set(Some([x, y]));
    nodes::set_global_position::<H>(&node, x, y);
}

/// The node called `name` that `camera` follows: the first of the tree of
/// `root`. A camera cannot follow itself nor what it carries: it would run
/// away from itself.
fn target<H: Host>(root: &H::Node, camera: &H::Node, name: &str) -> Option<H::Node> {
    if name.is_empty() {
        return None;
    }
    nodes::find_by_name::<H>(root, name)
        .filter(|target| !nodes::is_same_or_ancestor::<H>(camera, target))
}

/// Where `node` is in the world, seen in 2D.
fn place<H: Host>(node: &H::Node) -> [f32; 2] {
    let [x, y, _] = nodes::global_position::<H>(node);
    [x, y]
}

/// The part of the way still left after `delta` seconds, from 1 (all) to 0
/// (none): it shrinks the same in a second whatever the frame rate.
fn distance_left(smoothing: f32, delta: f32) -> f32 {
    if smoothing > 0.0 {
        (-delta / smoothing).exp()
    } else {
        0.0
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use super::*;
    use crate::node_classes::Camera2dFields;
    use crate::test_host::{TestHost, TestNode};

    /// A tree with a hero at `(4, 2)` and a camera that follows it.
    struct Stage {
        root: Rc<TestNode>,
        hero: Rc<TestNode>,
        eye: Rc<TestNode>,
    }

    impl Stage {
        fn new() -> Self {
            let root = Rc::new(TestNode::new("Game"));
            let hero = Rc::new(TestNode::new("Hero"));
            let eye = Rc::new(TestNode {
                camera: Some(Camera2dFields::new()),
                ..TestNode::new("Eye")
            });
            nodes::add_child::<TestHost>(&root, Rc::clone(&eye));
            nodes::add_child::<TestHost>(&root, Rc::clone(&hero));
            let stage = Self { root, hero, eye };
            stage.look().follow.set("Hero".to_owned());
            stage.put_hero(4.0, 2.0);
            stage
        }

        fn look(&self) -> &Camera2dFields {
            self.eye.camera.as_ref().expect("a camera")
        }

        fn put_hero(&self, x: f32, y: f32) {
            self.hero.node.x.set(x);
            self.hero.node.y.set(y);
        }

        fn step(&self, delta: f32) {
            let mut pending = Vec::new();
            follow::<TestHost>(&self.root, delta, &mut pending);
            assert!(pending.is_empty());
        }

        #[track_caller]
        fn assert_eye_at(&self, x: f32, y: f32) {
            let [seen_x, seen_y] = place::<TestHost>(&self.eye);
            assert!(
                (seen_x - x).abs() < 1e-4 && (seen_y - y).abs() < 1e-4,
                "({seen_x}, {seen_y}) is not ({x}, {y})"
            );
        }
    }

    #[test]
    fn without_smoothing_the_camera_stays_on_the_node() {
        let stage = Stage::new();
        stage.look().follow_y.set(1.0);

        stage.step(0.1);
        stage.assert_eye_at(4.0, 3.0);

        stage.put_hero(-1.0, 0.0);
        stage.step(0.1);
        stage.assert_eye_at(-1.0, 1.0);
    }

    #[test]
    fn a_smooth_camera_starts_on_the_node_and_then_trails_it() {
        let stage = Stage::new();
        stage.look().smoothing.set(0.5);

        stage.step(0.1);
        stage.assert_eye_at(4.0, 2.0);

        stage.put_hero(14.0, 2.0);
        stage.step(0.5);
        stage.assert_eye_at(14.0 - 10.0 * (-1.0_f32).exp(), 2.0);
    }

    #[test]
    fn smoothing_does_not_depend_on_the_frame_rate() {
        let [slow, fast] = [(1, 1.0), (10, 0.1)].map(|(frames, delta)| {
            let stage = Stage::new();
            stage.look().smoothing.set(0.3);
            stage.step(0.1);
            stage.put_hero(10.0, 0.0);
            for _ in 0..frames {
                stage.step(delta);
            }
            place::<TestHost>(&stage.eye)
        });

        assert!((slow[0] - fast[0]).abs() < 1e-3, "{slow:?} {fast:?}");
        assert!((slow[1] - fast[1]).abs() < 1e-3, "{slow:?} {fast:?}");
    }

    #[test]
    fn following_wins_over_the_place_given_by_the_parent() {
        let stage = Stage::new();
        nodes::add_child::<TestHost>(&stage.hero, Rc::clone(&stage.eye));
        stage.eye.node.x.set(5.0);
        stage.look().smoothing.set(0.5);
        stage.step(0.1);
        stage.assert_eye_at(4.0, 2.0);

        // Carried by the hero, it still trails it.
        stage.put_hero(14.0, 2.0);
        stage.step(0.5);

        stage.assert_eye_at(14.0 - 10.0 * (-1.0_f32).exp(), 2.0);
    }

    #[test]
    fn a_camera_that_follows_nothing_stays_where_it_is() {
        for name in ["", "Nobody", "Eye"] {
            let stage = Stage::new();
            stage.look().follow.set(name.to_owned());
            stage.eye.node.x.set(7.0);

            stage.step(0.1);

            stage.assert_eye_at(7.0, 0.0);
        }
    }

    #[test]
    fn a_camera_does_not_follow_what_it_carries() {
        let stage = Stage::new();
        nodes::add_child::<TestHost>(&stage.eye, Rc::clone(&stage.hero));

        stage.step(0.1);

        stage.assert_eye_at(0.0, 0.0);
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

        stage.assert_eye_at(4.0 + 20.0 * (-1.0_f32).exp(), 2.0);
    }
}
