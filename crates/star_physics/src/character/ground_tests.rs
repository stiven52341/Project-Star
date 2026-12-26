//! Characters on steps, slopes, moving platforms and things to push.

use star_math::{Quat, Vec2, Vec3};

use crate::{BodyId, BodyKind, BodySettings, Physics2d, Physics3d, Shape2d, Shape3d, TriangleMesh};

const FRAME: f32 = 1.0 / 60.0;
const SECOND: usize = 60;
/// How far a character may end from where it should: its gap and a little.
const NEAR: f32 = 0.03;

/// The shapes a character may have, all two units tall.
fn shapes() -> [Shape2d; 3] {
    [
        Shape2d::capsule(2.0, 0.5).unwrap(),
        Shape2d::rectangle(Vec2::new(1.0, 2.0)).unwrap(),
        Shape2d::circle(1.0).unwrap(),
    ]
}

fn character(shape: Shape2d) -> BodySettings {
    BodySettings::new(BodyKind::Character, shape)
}

fn capsule() -> BodySettings {
    character(shapes()[0])
}

fn body(kind: BodyKind, size: Vec2) -> BodySettings {
    BodySettings::new(kind, Shape2d::rectangle(size).unwrap())
}

fn add(physics: &mut Physics2d, settings: &BodySettings, x: f32, y: f32) -> BodyId {
    physics.add_body(settings, Vec2::new(x, y), 0.0).unwrap()
}

/// Adds a static block from `left` to `right` whose top is at `top`.
fn ground(physics: &mut Physics2d, left: f32, right: f32, top: f32) {
    let block = body(BodyKind::Static, Vec2::new(right - left, 1.0));
    add(physics, &block, f32::midpoint(left, right), top - 0.5);
}

/// Keeps `hero` walking at `speed` for some `frames`, calling `each` with
/// where its feet are and whether it is on a floor.
fn walk(
    physics: &mut Physics2d,
    hero: BodyId,
    speed: f32,
    frames: usize,
    mut each: impl FnMut(Vec2, bool),
) {
    for _ in 0..frames {
        let fall = physics.velocity(hero).unwrap().y;
        physics.set_velocity(hero, Vec2::new(speed, fall));
        physics.advance(FRAME);
        let at = physics.position(hero).unwrap() - Vec2::new(0.0, 1.0);
        each(at, physics.surfaces(hero).floor);
    }
}

fn feet(physics: &Physics2d, hero: BodyId) -> Vec2 {
    physics.position(hero).unwrap() - Vec2::new(0.0, 1.0)
}

/// A world with a character of `settings` standing at the origin of a
/// floor that ends at 2, where another at the height `top` starts.
fn world_with_step(settings: &BodySettings, top: f32) -> (Physics2d, BodyId) {
    let mut physics = Physics2d::default();
    ground(&mut physics, -20.0, 2.0, 0.0);
    ground(&mut physics, 2.0, 20.0, top);
    let hero = add(&mut physics, settings, 0.0, 1.02);
    walk(&mut physics, hero, 0.0, 20, |_, _| {});
    (physics, hero)
}

#[test]
fn stairs_are_climbed_and_descended_at_full_speed_without_leaving_the_floor() {
    for shape in shapes() {
        let mut physics = Physics2d::default();
        ground(&mut physics, -20.0, 2.0, 0.0);
        for (step, left) in (2..8_u8).enumerate() {
            let top = 0.25 * f32::from(u8::try_from(step).unwrap() + 1);
            let left = f32::from(left);
            ground(&mut physics, left, left + 1.0, top);
        }
        ground(&mut physics, 8.0, 30.0, 1.5);
        let hero = add(&mut physics, &character(shape), 0.0, 1.02);
        walk(&mut physics, hero, 0.0, 20, |_, _| {});

        walk(&mut physics, hero, 5.0, 2 * SECOND, |at, on_floor| {
            assert!(on_floor, "{shape:?} going up, at {at:?}");
        });
        let up = feet(&physics, hero);
        assert!(
            (up - Vec2::new(10.0, 1.5)).length() < 0.05,
            "{shape:?}: {up:?}"
        );

        walk(&mut physics, hero, -5.0, 2 * SECOND, |at, on_floor| {
            assert!(on_floor, "{shape:?} going down, at {at:?}");
        });
        let down = feet(&physics, hero);
        assert!(down.length() < 0.05, "{shape:?}: {down:?}");
        assert!(!physics.surfaces(hero).wall);
    }
}

#[test]
fn steps_higher_than_the_limit_are_walls() {
    let [capsule, rectangle, circle] = shapes();
    // A large round foot would roll over a lower step on its own.
    for (shape, step_height, top) in [
        (capsule, 0.3, 0.4),
        (rectangle, 0.3, 0.4),
        (circle, 0.3, 0.4),
        (capsule, 0.0, 0.2),
        (rectangle, 0.0, 0.2),
    ] {
        let mut settings = character(shape);
        settings.step_height = step_height;
        let (mut physics, hero) = world_with_step(&settings, top);

        walk(&mut physics, hero, 3.0, 2 * SECOND, |_, _| {});

        let stopped = feet(&physics, hero);
        assert!(
            stopped.x < 2.0 && stopped.y < NEAR,
            "{shape:?}, {top}: {stopped:?}"
        );
        assert!(physics.surfaces(hero).wall);
    }
}

#[test]
fn a_step_without_room_over_it_is_a_wall() {
    let (mut physics, hero) = world_with_step(&character(shapes()[1]), 0.25);
    // Between this ceiling and the step, 2.1 are left minus the step.
    ground(&mut physics, 2.0, 20.0, 3.1);
    walk(&mut physics, hero, 0.0, 2, |_, _| {});

    walk(&mut physics, hero, 3.0, SECOND, |_, _| {});

    let stopped = feet(&physics, hero);
    assert!(stopped.x < 2.0 && stopped.y < NEAR, "{stopped:?}");
}

#[test]
fn standing_on_the_edge_of_a_step_is_steady() {
    for shape in shapes() {
        let (mut physics, hero) = world_with_step(&character(shape), 0.25);
        physics.set_position(hero, Vec2::new(1.7, 1.26));
        walk(&mut physics, hero, 0.0, 5, |_, _| {});
        let start = feet(&physics, hero);

        walk(&mut physics, hero, 0.0, SECOND, |at, on_floor| {
            assert!(on_floor, "{shape:?}");
            assert!((at - start).length() < 1e-3, "{shape:?}: {start:?} {at:?}");
        });
    }
}

#[test]
fn a_character_stays_on_a_slope_that_goes_down_and_falls_off_a_cliff() {
    let tilt = 35.0_f32.to_radians();
    let mut physics = Physics2d::default();
    // Down to the right from the origin, 10 units long.
    let along = Vec2::new(tilt.cos(), -tilt.sin());
    let under = Vec2::new(-tilt.sin(), -tilt.cos());
    physics
        .add_body(
            &body(BodyKind::Static, Vec2::new(10.0, 1.0)),
            along * 5.0 + under * 0.5,
            -tilt,
        )
        .unwrap();
    ground(&mut physics, -20.0, 0.0, 0.0);
    let hero = add(&mut physics, &capsule(), -2.0, 1.02);
    walk(&mut physics, hero, 0.0, 20, |_, _| {});

    walk(&mut physics, hero, 8.0, SECOND, |at, on_floor| {
        assert!(on_floor, "{at:?}");
    });
    walk(&mut physics, hero, 8.0, SECOND, |_, _| {});

    assert!(!physics.surfaces(hero).floor);
    assert!(physics.velocity(hero).unwrap().y < -3.0);
}

#[test]
fn a_jump_leaves_the_floor_at_once() {
    let (mut physics, hero) = world_with_step(&capsule(), 0.0);

    physics.set_velocity(hero, Vec2::new(0.0, 1.0));
    physics.advance(FRAME);

    assert!(!physics.surfaces(hero).floor);
    assert!(feet(&physics, hero).y > 0.02);
}

#[test]
fn the_steepest_slope_is_the_characters_own() {
    let tilt = 55.0_f32.to_radians();
    for (max_slope, climbs) in [(60.0_f32, true), (50.0, false)] {
        let mut physics = Physics2d::default();
        let slope = body(BodyKind::Static, Vec2::new(100.0, 1.0));
        let under = Vec2::new(tilt.sin(), -tilt.cos()) * 0.5;
        physics.add_body(&slope, under, tilt).unwrap();
        let mut settings = capsule();
        settings.max_slope = max_slope.to_radians();
        let hero = add(&mut physics, &settings, 0.0, 2.0);
        walk(&mut physics, hero, 0.0, SECOND, |_, _| {});
        let start = feet(&physics, hero);

        walk(&mut physics, hero, 2.0, SECOND, |_, _| {});

        let end = feet(&physics, hero);
        assert_eq!(physics.surfaces(hero).floor, climbs, "{max_slope}");
        assert_eq!(end.y > start.y + 1.0, climbs, "{start:?} {end:?}");
    }
}

/// A world with a character standing on a kinematic platform.
fn world_with_platform(step_height: f32) -> (Physics2d, BodyId, BodyId) {
    let mut physics = Physics2d::default();
    let size = Vec2::new(6.0, 1.0);
    let platform = add(&mut physics, &body(BodyKind::Kinematic, size), 0.0, -0.5);
    let mut settings = capsule();
    settings.step_height = step_height;
    let hero = add(&mut physics, &settings, 0.0, 1.02);
    walk(&mut physics, hero, 0.0, 20, |_, _| {});
    (physics, platform, hero)
}

#[test]
fn platforms_carry_who_stands_on_them() {
    for step_height in [0.3, 0.0] {
        for velocity in [
            Vec2::new(4.0, 0.0),
            Vec2::new(0.0, 5.0),
            Vec2::new(0.0, -8.0),
            Vec2::new(-3.0, -3.0),
        ] {
            let (mut physics, platform, hero) = world_with_platform(step_height);
            physics.set_velocity(platform, velocity);

            for _ in 0..SECOND {
                walk(&mut physics, hero, 0.0, 1, |at, on_floor| {
                    assert!(on_floor, "{velocity:?}, at {at:?}");
                });
                let over = physics.position(hero).unwrap() - physics.position(platform).unwrap();
                assert!(
                    (over - Vec2::new(0.0, 1.5)).length() < NEAR,
                    "{velocity:?}: {over:?}"
                );
            }
            // Walking is over the platform.
            walk(&mut physics, hero, 2.0, SECOND, |_, on_floor| {
                assert!(on_floor);
            });
            let over = physics.position(hero).unwrap() - physics.position(platform).unwrap();
            assert!((over.x - 2.0).abs() < NEAR, "{velocity:?}: {over:?}");
        }
    }
}

#[test]
fn leaving_a_platform_keeps_its_speed() {
    let (mut physics, platform, hero) = world_with_platform(0.3);
    physics.set_velocity(platform, Vec2::new(4.0, 0.0));
    walk(&mut physics, hero, 0.0, 10, |_, _| {});

    physics.set_velocity(hero, Vec2::new(0.0, 5.0));
    physics.advance(FRAME);

    let velocity = physics.velocity(hero).unwrap();
    assert!((velocity.x - 4.0).abs() < 0.01, "{velocity:?}");
    assert!(velocity.y > 4.5, "{velocity:?}");
}

#[test]
fn a_platform_does_not_carry_a_character_into_a_wall() {
    let (mut physics, platform, hero) = world_with_platform(0.3);
    add(
        &mut physics,
        &body(BodyKind::Static, Vec2::new(1.0, 4.0)),
        2.5,
        2.5,
    );
    physics.set_velocity(platform, Vec2::new(2.0, 0.0));

    walk(&mut physics, hero, 0.0, SECOND + 30, |_, on_floor| {
        assert!(on_floor);
    });

    let at = feet(&physics, hero);
    assert!((at.x - 1.5).abs() < NEAR, "{at:?}");
}

#[test]
fn doors_push_characters_aside() {
    let mut physics = Physics2d::default();
    ground(&mut physics, -20.0, 20.0, 0.0);
    let door = add(
        &mut physics,
        &body(BodyKind::Kinematic, Vec2::new(1.0, 3.0)),
        -3.0,
        1.6,
    );
    let hero = add(&mut physics, &capsule(), 0.0, 1.02);
    physics.set_velocity(door, Vec2::new(3.0, 0.0));

    walk(&mut physics, hero, 0.0, 2 * SECOND, |_, _| {});

    let (door, hero) = (physics.position(door).unwrap(), feet(&physics, hero));
    assert!((door.x - 3.0).abs() < 0.1, "{door:?}");
    assert!((hero.x - door.x - 1.0).abs() < 0.1, "{hero:?} {door:?}");
    assert!(hero.y < NEAR);
}

/// Pushes a crate of `density` for a second and gives how far it went and
/// how far the character did.
fn pushed(density: f32) -> (f32, f32) {
    let mut physics = Physics2d::default();
    ground(&mut physics, -50.0, 50.0, 0.0);
    let mut heavy = body(BodyKind::Dynamic, Vec2::ONE);
    heavy.density = density;
    let start = 1.1;
    let crate_ = add(&mut physics, &heavy, start, 0.5);
    let hero = add(&mut physics, &capsule(), 0.0, 1.02);
    walk(&mut physics, hero, 0.0, 20, |_, _| {});

    walk(&mut physics, hero, 3.0, SECOND, |at, on_floor| {
        assert!(on_floor && at.y < NEAR, "{at:?}");
    });

    let at = physics.position(crate_).unwrap();
    assert!((at.y - 0.5).abs() < 0.1, "{at:?}");
    let hero = feet(&physics, hero).x;
    assert!(at.x - hero > 0.95, "inside the crate: {hero} {at:?}");
    (at.x - start, hero)
}

#[test]
fn crates_are_pushed_by_the_mass_of_the_character() {
    let (light, hero) = pushed(0.2);
    let (heavy, _) = pushed(20.0);
    let (huge, stopped) = pushed(5000.0);

    assert!(light > 2.0 && hero > 2.0, "{light} {hero}");
    assert!(heavy > 0.1 && heavy < light, "{heavy} {light}");
    assert!(huge < 0.02 && stopped < 0.2, "{huge} {stopped}");
}

#[test]
fn pushed_crates_are_not_steps() {
    let mut physics = Physics2d::default();
    ground(&mut physics, -50.0, 50.0, 0.0);
    let low = body(BodyKind::Dynamic, Vec2::new(1.0, 0.25));
    let low = add(&mut physics, &low, 1.5, 0.125);
    let hero = add(&mut physics, &character(shapes()[1]), 0.0, 1.02);
    walk(&mut physics, hero, 0.0, 20, |_, _| {});

    walk(&mut physics, hero, 3.0, SECOND, |at, _| {
        assert!(at.y < NEAR, "{at:?}");
    });

    assert!(physics.position(low).unwrap().x > 2.5);
}

fn capsule_3d() -> BodySettings<Shape3d> {
    BodySettings::new(BodyKind::Character, Shape3d::capsule(2.0, 0.5).unwrap())
}

fn walk_3d(physics: &mut Physics3d, hero: crate::BodyId3d, x: f32, z: f32, frames: usize) -> bool {
    let mut always_on_floor = true;
    for _ in 0..frames {
        let fall = physics.velocity(hero).unwrap().y;
        physics.set_velocity(hero, Vec3::new(x, fall, z));
        physics.advance(FRAME);
        always_on_floor &= physics.surfaces(hero).floor;
    }
    always_on_floor
}

/// Adds a static box from `low` to `high`: its triangles if `as_mesh`.
fn box_3d(physics: &mut Physics3d, low: Vec3, high: Vec3, as_mesh: bool) {
    let (size, center) = (high - low, (low + high) * 0.5);
    if !as_mesh {
        let settings = BodySettings::new(BodyKind::Static, Shape3d::cuboid(size).unwrap());
        physics.add_body(&settings, center, Quat::IDENTITY).unwrap();
        return;
    }
    let corners = (0..8)
        .map(|corner| {
            let coordinate = |bit: u32| if corner & bit == 0 { -0.5 } else { 0.5 };
            Vec3::new(coordinate(1), coordinate(2), coordinate(4))
        })
        .collect();
    let faces: [[u32; 4]; 6] = [
        [0, 2, 3, 1],
        [4, 5, 7, 6],
        [0, 1, 5, 4],
        [2, 6, 7, 3],
        [0, 4, 6, 2],
        [1, 3, 7, 5],
    ];
    let triangles = faces
        .iter()
        .flat_map(|&[a, b, c, d]| [[a, b, c], [a, c, d]])
        .collect();
    let mesh = TriangleMesh::new(corners, triangles).unwrap();
    let settings = BodySettings::new(BodyKind::Static, Shape3d::mesh());
    physics
        .add_mesh_body(&settings, &mesh, size, center, Quat::IDENTITY)
        .unwrap();
}

#[test]
fn stairs_are_climbed_in_3d_at_an_angle_and_as_meshes() {
    for as_mesh in [false, true] {
        let mut physics = Physics3d::default();
        let mut add = |left: f32, right: f32, top: f32| {
            let (low, high) = (Vec3::new(left, -1.0, -20.0), Vec3::new(right, top, 20.0));
            box_3d(&mut physics, low, high, as_mesh);
        };
        add(-20.0, 2.0, 0.0);
        for step in 0..4_u8 {
            let left = 2.0 + 0.5 * f32::from(step);
            add(left, left + 0.5, 0.2 * f32::from(step + 1));
        }
        add(4.0, 20.0, 1.0);
        let start = Vec3::new(0.0, 1.02, 0.0);
        let hero = physics
            .add_body(&capsule_3d(), start, Quat::IDENTITY)
            .unwrap();
        walk_3d(&mut physics, hero, 0.0, 0.0, 20);

        assert!(
            walk_3d(&mut physics, hero, 3.0, 2.0, 2 * SECOND),
            "{as_mesh}"
        );
        let up = physics.position(hero).unwrap();
        assert!(
            (up - Vec3::new(6.0, 2.0, 4.0)).length() < 0.1,
            "{as_mesh}: {up:?}"
        );

        assert!(
            walk_3d(&mut physics, hero, -3.0, -2.0, 2 * SECOND),
            "{as_mesh}"
        );
        let down = physics.position(hero).unwrap();
        assert!(
            (down - Vec3::new(0.0, 1.0, 0.0)).length() < 0.1,
            "{as_mesh}: {down:?}"
        );
    }
}

#[test]
fn a_mesh_wall_is_not_a_step() {
    let mut physics = Physics3d::default();
    box_3d(
        &mut physics,
        Vec3::new(-20.0, -1.0, -20.0),
        Vec3::new(20.0, 0.0, 20.0),
        true,
    );
    box_3d(
        &mut physics,
        Vec3::new(2.0, -1.0, -20.0),
        Vec3::new(3.0, 5.0, 20.0),
        true,
    );
    let hero = physics
        .add_body(&capsule_3d(), Vec3::new(0.0, 1.02, 0.0), Quat::IDENTITY)
        .unwrap();

    walk_3d(&mut physics, hero, 3.0, 1.0, 2 * SECOND);

    let at = physics.position(hero).unwrap();
    assert!(
        (at.x - 1.5).abs() < NEAR && (at.y - 1.0).abs() < NEAR,
        "{at:?}"
    );
    assert!((at.z - 2.0).abs() < 0.1, "{at:?}");
}
