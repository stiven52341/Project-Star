use std::rc::Rc;

use super::*;
use crate::List;
use crate::scene_fields::SceneValue;
use crate::scenes::{
    SceneAnimator, SceneBody, SceneBone, SceneCamera, SceneCamera3D, SceneCameraLimits,
    SceneSprite, SceneTransform, SceneTransform3D,
};
use crate::test_host::TestHost;

fn node(name: &str, class: Option<&str>, parent: Option<usize>) -> SceneNode {
    SceneNode {
        name: name.to_owned(),
        class: class.map(str::to_owned),
        tags: Vec::new(),
        visible: true,
        parent,
        transform: None,
        sprite: None,
        body: None,
        transform_3d: None,
        mesh: None,
        light: None,
        light_2d: None,
        camera: None,
        camera_3d: None,
        animator: None,
        bone: None,
        model: None,
        sound_player: None,
        fields: Vec::new(),
    }
}

fn sprite() -> SceneSprite {
    SceneSprite {
        texture: "ship.png".to_owned(),
        width: 2.0,
        height: 3.0,
        layer: 4,
        pixelated: true,
        color: [0.5, 0.5, 0.5, 1.0],
        columns: 4,
        rows: 2,
        frame: 5,
        frames: "ship.frames".to_owned(),
        animation: "fly".to_owned(),
        region: [16, 8, 32, 24],
        slice: "wing".to_owned(),
        anchor: [0.5, 0.0],
    }
}

fn names(nodes: &List<Rc<crate::test_host::TestNode>>) -> Vec<String> {
    nodes
        .to_vec()
        .iter()
        .map(|node| node.node.name.get())
        .collect()
}

#[test]
fn nodes_are_added_to_their_parents_and_the_root_is_given() {
    let nodes = [
        node("Level", None, None),
        node("Floor", None, Some(0)),
        node("Lamp", None, Some(1)),
    ];

    let root = build::<TestHost>(&nodes).expect("built");

    assert_eq!(root.node.name.get(), "Level");
    assert_eq!(names(&nodes::children::<TestHost>(&root)), ["Floor"]);
    let floor = nodes::find_child::<TestHost>(&root, "Floor").expect("floor");
    assert_eq!(names(&nodes::children::<TestHost>(&floor)), ["Lamp"]);
}

#[test]
fn hidden_scene_nodes_are_built_hidden() {
    let ghost = SceneNode {
        visible: false,
        ..node("Ghost", None, Some(0))
    };
    let nodes = [node("Level", None, None), ghost];

    let root = build::<TestHost>(&nodes).expect("built");

    assert!(root.node.visible.get());
    let ghost = nodes::find_child::<TestHost>(&root, "Ghost").expect("ghost");
    assert!(!ghost.node.visible.get());
}

#[test]
fn animators_take_their_file_and_play_their_first_animation() {
    let animator = SceneNode {
        animator: Some(SceneAnimator {
            animations: "knight.anim".to_owned(),
            animation: "idle".to_owned(),
            states: "knight.states".to_owned(),
        }),
        ..node("Animator", None, Some(0))
    };
    let nodes = [node("Knight", None, None), animator];

    let root = build::<TestHost>(&nodes).expect("built");

    let animator = nodes::find_child::<TestHost>(&root, "Animator").expect("animator");
    let file = TestHost::with_animator(&animator, |fields| fields.animations.get());
    assert_eq!(file.as_deref(), Some("knight.anim"));
    let states = TestHost::with_animator(&animator, |fields| fields.states.get());
    assert_eq!(states.as_deref(), Some("knight.states"));
    assert_eq!(crate::tracks::animation::<TestHost>(&animator), "idle");
    assert!(crate::tracks::is_playing::<TestHost>(&animator));
}

#[test]
fn scenes_without_nodes_cannot_be_built() {
    assert_eq!(
        build::<TestHost>(&[]).err().as_deref(),
        Some("it has no nodes")
    );
}

#[test]
fn nodes_without_a_class_are_what_their_parts_show() {
    let mut ship = node("Ship", None, None);
    ship.sprite = Some(sprite());
    ship.tags = vec!["player".to_owned()];
    ship.transform = Some(SceneTransform {
        x: 1.0,
        y: 2.0,
        rotation: 0.5,
        scale_x: 1.0,
        scale_y: 1.0,
    });

    let built = build::<TestHost>(&[ship]).expect("built");

    let look = built.sprite.as_ref().expect("a sprite");
    assert_eq!(look.texture.get(), "ship.png");
    assert_eq!(look.layer.get(), 4);
    assert_eq!(look.color.get(), [0.5, 0.5, 0.5, 1.0]);
    let sheet = (look.columns.get(), look.rows.get(), look.frame.get());
    assert_eq!(sheet, (4, 2, 5));
    assert_eq!(look.frames.get(), "ship.frames");
    let region = [
        look.region_x.get(),
        look.region_y.get(),
        look.region_width.get(),
        look.region_height.get(),
    ];
    assert_eq!(region, [16, 8, 32, 24]);
    assert_eq!((look.anchor_x.get(), look.anchor_y.get()), (0.5, 0.0));
    assert_eq!(look.slice.get(), "wing");
    assert_eq!(crate::animations::animation::<TestHost>(&built), "fly");
    assert!(crate::animations::is_playing::<TestHost>(&built));
    assert!(nodes::has_tag::<TestHost>(&built, "player"));
    assert!((built.node.y.get() - 2.0).abs() < f32::EPSILON);
}

#[test]
fn engine_classes_need_their_parts() {
    let error = build::<TestHost>(&[node("Ship", Some("Sprite"), None)]).err();

    assert_eq!(
        error.as_deref(),
        Some("node \"Ship\": a `Sprite` needs a `[node.sprite]`")
    );
}

#[test]
fn parts_must_fit_the_class() {
    let mut lamp = node("Lamp", Some("Node"), None);
    lamp.camera = Some(SceneCamera {
        view_height: 4.0,
        main: true,
        follow: "Hero".to_owned(),
        smoothing: 0.5,
        follow_offset: [1.0, 2.0],
        dead_zone: [3.0, 4.0],
        limits: SceneCameraLimits {
            left: Some(-5.0),
            ..SceneCameraLimits::default()
        },
    });
    let mut flat = node("Flat", Some("Enemy"), None);
    flat.transform_3d = Some(SceneTransform3D {
        x: 0.0,
        y: 0.0,
        z: 0.0,
        pitch: 0.0,
        yaw: 0.0,
        roll: 0.0,
        scale_x: 1.0,
        scale_y: 1.0,
        scale_z: 1.0,
    });

    let camera = build::<TestHost>(&[lamp]).err();
    let deep = build::<TestHost>(&[flat]).err();

    assert_eq!(
        camera.as_deref(),
        Some("node \"Lamp\": it is a 2D camera, but `Node` is not a `Camera2D`")
    );
    assert_eq!(
        deep.as_deref(),
        Some("node \"Flat\": it is placed in 3D, but `Enemy` is not a `Node3D`")
    );
}

#[test]
fn cameras_take_their_settings() {
    let mut eye = node("Eye", None, None);
    eye.camera = Some(SceneCamera {
        view_height: 4.0,
        main: true,
        follow: "Hero".to_owned(),
        smoothing: 0.5,
        follow_offset: [1.0, 2.0],
        dead_zone: [3.0, 4.0],
        limits: SceneCameraLimits {
            left: Some(-5.0),
            ..SceneCameraLimits::default()
        },
    });

    let built = build::<TestHost>(&[eye]).expect("built");

    let camera = built.camera.as_ref().expect("a camera");
    assert!(camera.main.get());
    assert!((camera.view_height.get() - 4.0).abs() < f32::EPSILON);
    assert_eq!(camera.follow.get(), "Hero");
    assert_eq!(camera.smoothing.get().to_bits(), 0.5_f32.to_bits());
    assert_eq!([camera.follow_x.get(), camera.follow_y.get()], [1.0, 2.0]);
    assert_eq!(
        [camera.dead_zone_width.get(), camera.dead_zone_height.get()],
        [3.0, 4.0]
    );
    assert_eq!(camera.limit_left.get(), Some(-5.0));
    assert_eq!(camera.limit_right.get(), None);
}

#[test]
fn cameras_3d_take_their_projection_and_what_they_follow() {
    let mut eye = node("Eye", None, None);
    eye.camera_3d = Some(SceneCamera3D {
        projection: "oblique".to_owned(),
        fov: 1.0,
        size: 6.0,
        oblique_angle: 0.5,
        oblique_depth: 1.0,
        main: false,
        orbit: SceneOrbit {
            follow: "Hero".to_owned(),
            distance: 8.0,
            smoothing: 0.5,
            offset: [1.0, 2.0, 3.0],
            turn_speed: 4.0,
            mouse_sensitivity: 0.125,
            pitches: [-1.0, 0.25],
            actions: ["a", "b", "c", "d"].map(str::to_owned),
        },
    });

    let built = build::<TestHost>(&[eye]).expect("built");

    let camera = built.camera_3d.as_ref().expect("a 3D camera");
    assert_eq!(camera.projection.get(), "oblique");
    assert!((camera.size.get() - 6.0).abs() < f32::EPSILON);
    assert!((camera.oblique_angle.get() - 0.5).abs() < f32::EPSILON);
    assert!((camera.oblique_depth.get() - 1.0).abs() < f32::EPSILON);
    assert_eq!(camera.follow.get(), "Hero");
    let numbers = [
        &camera.distance,
        &camera.smoothing,
        &camera.follow_x,
        &camera.follow_y,
        &camera.follow_z,
        &camera.turn_speed,
        &camera.mouse_sensitivity,
        &camera.min_pitch,
        &camera.max_pitch,
    ];
    assert_eq!(
        numbers.map(crate::Field::get),
        [8.0, 0.5, 1.0, 2.0, 3.0, 4.0, 0.125, -1.0, 0.25]
    );
    let actions = [
        &camera.left_action,
        &camera.right_action,
        &camera.up_action,
        &camera.down_action,
    ];
    assert_eq!(actions.map(crate::Field::get), ["a", "b", "c", "d"]);
}

#[test]
fn script_classes_get_their_exported_fields() {
    let mut enemy = node("Bat", Some("Enemy"), None);
    enemy.fields = vec![("speed".to_owned(), SceneValue::Float(7.0))];
    let mut wrong = node("Rat", Some("Enemy"), None);
    wrong.fields = vec![("size".to_owned(), SceneValue::Float(1.0))];

    let built = build::<TestHost>(&[enemy]).expect("built");
    let error = build::<TestHost>(&[wrong]).err();

    assert_eq!(built.calls(), ["speed 7"]);
    assert_eq!(
        error.as_deref(),
        Some("node \"Rat\": `Enemy` has no `export var size`")
    );
}

#[test]
fn bodies_take_the_scene_s_surface() {
    let mut ball = node("Ball", None, None);
    ball.body = Some(SceneBody {
        kind: "dynamic".to_owned(),
        shape: "circle".to_owned(),
        radius: 0.25,
        width: 1.0,
        height: 1.0,
        depth: 1.0,
        offset: [0.0, 0.5, 0.0],
        gravity_scale: 0.5,
        fixed_rotation: true,
        friction: 0.1,
        bounciness: 0.9,
        density: 2.0,
        max_slope: 0.5,
        step_height: 0.75,
        sensor: false,
    });

    let built = build::<TestHost>(&[ball]).expect("built");

    let body = built.node.body.get().expect("a body");
    assert_eq!(body.shape.get(), "circle");
    assert!((body.bounciness.get() - 0.9).abs() < f32::EPSILON);
    assert!(body.fixed_rotation.get());
    assert!((body.max_slope.get() - 0.5).abs() < f32::EPSILON);
    assert!((body.step_height.get() - 0.75).abs() < f32::EPSILON);
}

#[test]
fn bones_take_their_length_and_are_bones_without_a_class() {
    let bone = SceneNode {
        bone: Some(SceneBone { length: 1.5 }),
        ..node("Arm", None, Some(0))
    };
    let nodes = [node("Knight", None, None), bone];

    let root = build::<TestHost>(&nodes).expect("built");

    let arm = nodes::find_child::<TestHost>(&root, "Arm").expect("arm");
    let length = TestHost::with_bone(&arm, |fields| fields.length.get());
    assert_eq!(length, Some(1.5));
    let error = build::<TestHost>(&[SceneNode {
        bone: Some(SceneBone { length: 1.0 }),
        ..node("Arm", Some("Node"), None)
    }])
    .err();
    assert!(error.is_some_and(|error| error.contains("not a `Bone2D`")));
}
