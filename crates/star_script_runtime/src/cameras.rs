//! Cameras that follow a node of the game, and 2D ones that stay within
//! its level (decision 101).

use crate::node_classes::Camera2dFields;
use crate::nodes::{self, Host};
use crate::orbits;

/// Moves every `Camera2D` and `Camera3D` of the tree of `root` that follows a node, once
/// everything else has moved in the frame, so none is a frame late.
///
/// `shown` is the width and height of the world the window shows for each
/// unit of a 2D camera's `view_height`, or `None` while it shows nothing.
/// `pending` is a reused list, left empty.
pub fn follow<H: Host>(
    root: &H::Node,
    delta: f32,
    shown: Option<[f32; 2]>,
    pending: &mut Vec<H::Node>,
) {
    pending.push(root.clone());
    while let Some(node) = pending.pop() {
        if let Some(camera) = H::as_camera_2d(&node) {
            follow_2d::<H>(root, &camera, delta, shown);
        } else if let Some(camera) = H::as_camera_3d(&node) {
            orbits::follow::<H>(root, &camera, delta);
        }
        pending.extend(H::node(&node).children().iter().cloned());
    }
}

/// The middle of what `look`, a camera placed at `center`, shows: `center`,
/// or the closest place to it from where the view is within the camera's
/// limits. Only what is seen changes: the camera's node stays where it is,
/// so a limit never moves it away from what carries it. `shown` is as in
/// [`follow`].
#[must_use]
pub fn view_center(look: &Camera2dFields, center: [f32; 2], shown: Option<[f32; 2]>) -> [f32; 2] {
    let Some([half_width, half_height]) = half_view(look, shown) else {
        return center;
    };
    let [x, y] = center;
    [
        within_limits(x, half_width, look.limit_left.get(), look.limit_right.get()),
        within_limits(
            y,
            half_height,
            look.limit_bottom.get(),
            look.limit_top.get(),
        ),
    ]
}

/// Half the width and height of the world `look` shows.
fn half_view(look: &Camera2dFields, shown: Option<[f32; 2]>) -> Option<[f32; 2]> {
    let view_height = look.view_height.get().max(0.0);
    shown.map(|sides| sides.map(|side| side * view_height / 2.0))
}

/// The closest place to `center` from where a view that reaches `half` to
/// each side stays between `low` and `high`; the middle of them if they are
/// closer than the view is long.
fn within_limits(center: f32, half: f32, low: Option<f32>, high: Option<f32>) -> f32 {
    if let (Some(low), Some(high)) = (low, high)
        && high - low < 2.0 * half
    {
        return f32::midpoint(low, high);
    }
    let center = low.map_or(center, |low| center.max(low + half));
    high.map_or(center, |high| center.min(high - half))
}

/// Moves `camera` towards what it follows. The first time it goes there at
/// once: a level does not start with the camera travelling to the player.
fn follow_2d<H: Host>(root: &H::Node, camera: &H::Camera2D, delta: f32, shown: Option<[f32; 2]>) {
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
    let zone = half_dead_zone(look, shown);
    let [x, y] = [0, 1].map(|axis| {
        // The closest place that has the node within the dead zone.
        let aim = from[axis]
            .max(goal[axis] - zone[axis])
            .min(goal[axis] + zone[axis]);
        aim + (from[axis] - aim) * left
    });
    look.followed_to.set(Some([x, y]));
    nodes::set_global_position::<H>(&node, x, y);
}

/// Half the width and height of the dead zone of `look`, never larger than
/// its view: on a narrow screen the node would leave it otherwise.
fn half_dead_zone(look: &Camera2dFields, shown: Option<[f32; 2]>) -> [f32; 2] {
    let zone =
        [look.dead_zone_width.get(), look.dead_zone_height.get()].map(|side| side.max(0.0) / 2.0);
    match half_view(look, shown) {
        Some(view) => [0, 1].map(|axis| zone[axis].min(view[axis])),
        None => zone,
    }
}

/// The node called `name` that `camera` follows: the first of the tree of
/// `root`. A camera cannot follow itself nor what it carries: it would run
/// away from itself.
pub(crate) fn target<H: Host>(root: &H::Node, camera: &H::Node, name: &str) -> Option<H::Node> {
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
pub(crate) fn distance_left(smoothing: f32, delta: f32) -> f32 {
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
    use crate::test_host::{TestHost, TestNode};

    /// A window twice as wide as tall.
    const WIDE: Option<[f32; 2]> = Some([2.0, 1.0]);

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
            self.step_in(delta, WIDE);
        }

        fn step_in(&self, delta: f32, shown: Option<[f32; 2]>) {
            let mut pending = Vec::new();
            follow::<TestHost>(&self.root, delta, shown, &mut pending);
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

    #[test]
    fn the_node_drags_the_camera_only_out_of_its_dead_zone() {
        let stage = Stage::new();
        stage.look().view_height.set(20.0);
        stage.look().dead_zone_width.set(4.0);
        stage.step(0.1);
        stage.assert_eye_at(4.0, 2.0);

        stage.put_hero(5.5, 2.5);
        stage.step(0.1);
        stage.assert_eye_at(4.0, 2.5);

        stage.put_hero(9.0, 2.5);
        stage.step(0.1);
        stage.assert_eye_at(7.0, 2.5);

        stage.put_hero(0.0, 2.5);
        stage.step(0.1);
        stage.assert_eye_at(2.0, 2.5);
    }

    #[test]
    fn a_smooth_camera_stops_with_the_node_at_the_edge_of_the_dead_zone() {
        let stage = Stage::new();
        stage.look().view_height.set(20.0);
        stage.look().dead_zone_width.set(4.0);
        stage.look().smoothing.set(0.5);
        stage.step(0.1);

        stage.put_hero(16.0, 2.0);
        stage.step(0.5);

        stage.assert_eye_at(14.0 - 10.0 * (-1.0_f32).exp(), 2.0);
    }

    #[test]
    fn a_dead_zone_is_never_larger_than_the_view() {
        let stage = Stage::new();
        stage.look().view_height.set(4.0);
        stage.look().dead_zone_width.set(100.0);
        stage.step(0.1);

        stage.put_hero(14.0, 2.0);
        // Nothing is shown while minimized, so the zone is the whole one.
        stage.step_in(0.1, None);
        stage.assert_eye_at(4.0, 2.0);
        stage.step(0.1);
        stage.assert_eye_at(10.0, 2.0);
    }

    #[test]
    fn a_dead_zone_without_a_size_is_none() {
        for size in [-3.0, f32::NAN] {
            let stage = Stage::new();
            stage.look().dead_zone_width.set(size);
            stage.step(0.1);
            stage.put_hero(5.0, 2.0);
            stage.step(0.1);
            stage.assert_eye_at(5.0, 2.0);
        }
    }

    /// A camera that shows 8 by 4 units in a [`WIDE`] window.
    fn limited([left, right]: [Option<f32>; 2], [bottom, top]: [Option<f32>; 2]) -> Camera2dFields {
        let look = Camera2dFields::new();
        look.view_height.set(4.0);
        look.limit_left.set(left);
        look.limit_right.set(right);
        look.limit_bottom.set(bottom);
        look.limit_top.set(top);
        look
    }

    #[test]
    fn the_view_never_goes_past_its_limits() {
        let look = limited([Some(0.0), Some(20.0)], [Some(-1.0), None]);

        for (center, seen) in [
            ([10.0, 5.0], [10.0, 5.0]),
            ([1.0, -9.0], [4.0, 1.0]),
            ([19.0, 900.0], [16.0, 900.0]),
        ] {
            assert_eq!(view_center(&look, center, WIDE), seen);
        }
        // A narrower window gets closer to the sides.
        assert_eq!(view_center(&look, [1.0, 5.0], Some([1.0, 1.0])), [2.0, 5.0]);
    }

    #[test]
    fn a_level_smaller_than_the_view_is_shown_in_its_middle() {
        let look = limited([Some(0.0), Some(6.0)], [None, None]);

        assert_eq!(view_center(&look, [50.0, 1.0], WIDE), [3.0, 1.0]);
    }

    #[test]
    fn a_camera_without_limits_or_window_shows_where_it_is() {
        let free = limited([None, None], [None, None]);
        let kept = limited([Some(0.0), None], [None, None]);

        assert_eq!(view_center(&free, [-7.0, 3.0], WIDE), [-7.0, 3.0]);
        assert_eq!(view_center(&kept, [-7.0, 3.0], None), [-7.0, 3.0]);
    }

    #[test]
    fn limits_do_not_move_the_camera_s_node() {
        let stage = Stage::new();
        stage.look().limit_right.set(0.0.into());

        stage.step(0.1);

        stage.assert_eye_at(4.0, 2.0);
    }
}
