//! Character bodies walking, falling and sliding in 2D and 3D worlds.

use crate::{
    BodyId, BodyId3d, BodyKind, BodySettings, ContactPhase, Physics2d, Physics3d, Shape2d, Shape3d,
    Surfaces, TriangleMesh,
};
use star_math::{Quat, Vec2, Vec3};

/// Seconds of a test frame: a 60 Hz screen.
const FRAME: f32 = 1.0 / 60.0;
/// Frames of a second.
const SECOND: usize = 60;
/// How far a character may end from where it should: its gap and a little.
const NEAR: f32 = 0.03;

const FLOOR: Surfaces = Surfaces {
    floor: true,
    wall: false,
    ceiling: false,
};

fn character() -> BodySettings {
    BodySettings::new(BodyKind::Character, Shape2d::capsule(2.0, 0.5).unwrap())
}

fn block(size: Vec2) -> BodySettings {
    BodySettings::new(BodyKind::Static, Shape2d::rectangle(size).unwrap())
}

fn add(physics: &mut Physics2d, settings: &BodySettings, x: f32, y: f32) -> BodyId {
    physics.add_body(settings, Vec2::new(x, y), 0.0).unwrap()
}

/// A world with a wide floor whose top is at height 0.
fn world_with_floor() -> Physics2d {
    let mut physics = Physics2d::default();
    add(&mut physics, &block(Vec2::new(100.0, 1.0)), 0.0, -0.5);
    physics
}

/// Keeps `body` walking at `speed` for some `frames`, as a script does.
fn walk(physics: &mut Physics2d, body: BodyId, speed: f32, frames: usize) {
    for _ in 0..frames {
        let fall = physics.velocity(body).unwrap().y;
        physics.set_velocity(body, Vec2::new(speed, fall));
        physics.advance(FRAME);
    }
}

fn position(physics: &Physics2d, body: BodyId) -> Vec2 {
    physics.position(body).unwrap()
}

#[test]
fn a_character_falls_and_stands_still() {
    let mut physics = world_with_floor();
    let hero = add(&mut physics, &character(), 0.0, 3.0);

    walk(&mut physics, hero, 0.0, SECOND / 4);
    assert_eq!(physics.surfaces(hero), Surfaces::default());
    assert!(physics.velocity(hero).unwrap().y < -2.0);

    walk(&mut physics, hero, 0.0, 2 * SECOND);
    let landed = position(&physics, hero);
    assert!((landed.y - 1.0).abs() < NEAR, "{landed:?}");
    for _ in 0..SECOND {
        physics.advance(FRAME);
        assert_eq!(physics.surfaces(hero), FLOOR);
    }
    let still = position(&physics, hero);
    assert!((still.y - landed.y).abs() < 1e-3 && still.x.abs() < 1e-3);
    assert_eq!(physics.velocity(hero), Some(Vec2::ZERO));
}

#[test]
fn a_character_added_with_its_floor_does_not_sink() {
    for height in [1.0, 0.95] {
        let mut physics = world_with_floor();
        let hero = add(&mut physics, &character(), 0.0, height);
        physics.set_velocity(hero, Vec2::new(0.0, -10.0));

        walk(&mut physics, hero, 0.0, SECOND);

        let feet = position(&physics, hero).y - 1.0;
        assert!(feet.abs() < NEAR + 0.05, "from {height}: {feet}");
        assert!(physics.surfaces(hero).floor);
    }
}

#[test]
fn a_character_walks_at_its_speed_over_the_seams_of_a_floor() {
    let shapes = [
        Shape2d::capsule(2.0, 0.5).unwrap(),
        Shape2d::rectangle(Vec2::new(1.0, 2.0)).unwrap(),
        Shape2d::circle(1.0).unwrap(),
    ];
    for shape in shapes {
        let mut physics = Physics2d::default();
        for tile in -2..12_i16 {
            add(&mut physics, &block(Vec2::ONE), f32::from(tile), -0.5);
        }
        let settings = BodySettings::new(BodyKind::Character, shape);
        let hero = add(&mut physics, &settings, 0.0, 1.02);
        walk(&mut physics, hero, 0.0, 10);

        walk(&mut physics, hero, 4.0, 2 * SECOND);

        let walked = position(&physics, hero);
        assert!((walked.x - 8.0).abs() < 0.05, "{shape:?}: {walked:?}");
        assert_eq!(physics.surfaces(hero), FLOOR, "{shape:?}");
        assert_eq!(physics.rotation(hero), Some(0.0));
    }
}

#[test]
fn a_wall_stops_a_character_that_still_falls_beside_it() {
    let mut physics = world_with_floor();
    add(&mut physics, &block(Vec2::new(1.0, 20.0)), 2.0, 10.0);
    let hero = add(&mut physics, &character(), 0.0, 8.0);

    walk(&mut physics, hero, 5.0, SECOND / 2);

    let falling = position(&physics, hero);
    assert!((falling.x - 1.0).abs() < NEAR, "{falling:?}");
    let surfaces = physics.surfaces(hero);
    assert!(surfaces.wall && !surfaces.floor, "{surfaces:?}");
    // Half a second falls about 1.2 units.
    assert!(falling.y < 7.0, "{falling:?}");
    let velocity = physics.velocity(hero).unwrap();
    assert!(velocity.x.abs() < 1e-3 && velocity.y < -4.0, "{velocity:?}");

    walk(&mut physics, hero, 5.0, 2 * SECOND);
    let surfaces = physics.surfaces(hero);
    assert!(surfaces.wall && surfaces.floor, "{surfaces:?}");

    walk(&mut physics, hero, -5.0, SECOND / 2);
    assert!(position(&physics, hero).x < -1.0);
}

#[test]
fn a_jump_ends_at_the_ceiling() {
    let mut physics = world_with_floor();
    add(&mut physics, &block(Vec2::new(10.0, 1.0)), 0.0, 3.5);
    let hero = add(&mut physics, &character(), 0.0, 1.02);
    walk(&mut physics, hero, 0.0, 10);

    physics.set_velocity(hero, Vec2::new(0.0, 8.0));
    let mut hit = false;
    for _ in 0..SECOND {
        physics.advance(FRAME);
        let surfaces = physics.surfaces(hero);
        if surfaces.ceiling {
            hit = true;
            assert!(!surfaces.floor);
            assert!(physics.velocity(hero).unwrap().y <= 0.0);
        }
        assert!(position(&physics, hero).y < 2.0);
    }

    assert!(hit);
    assert_eq!(physics.surfaces(hero), FLOOR);
}

#[test]
fn a_fast_character_does_not_go_through_a_thin_wall() {
    let mut physics = world_with_floor();
    add(&mut physics, &block(Vec2::new(0.05, 4.0)), 5.0, 2.0);
    let hero = add(&mut physics, &character(), 0.0, 1.02);

    walk(&mut physics, hero, 300.0, SECOND / 2);

    assert!(position(&physics, hero).x < 5.0);
}

#[test]
fn impulses_move_characters_by_their_mass() {
    let mut physics = Physics2d::new(Vec2::ZERO);
    let mut settings = character();
    settings.shape = Shape2d::rectangle(Vec2::new(1.0, 2.0)).unwrap();
    settings.density = 3.0;
    let hero = add(&mut physics, &settings, 0.0, 0.0);

    physics.apply_impulse(hero, Vec2::new(12.0, 0.0));
    physics.advance(FRAME);

    // Mass 6: twice as wide as deep, three to the square unit.
    let velocity = physics.velocity(hero).unwrap();
    assert!((velocity.x - 2.0).abs() < 1e-3, "{velocity:?}");
}

#[test]
fn without_gravity_a_character_slides_along_walls() {
    let mut physics = Physics2d::new(Vec2::ZERO);
    add(&mut physics, &block(Vec2::new(1.0, 40.0)), 2.0, 0.0);
    let hero = add(&mut physics, &character(), 0.0, 0.0);

    for _ in 0..SECOND {
        physics.set_velocity(hero, Vec2::new(3.0, 3.0));
        physics.advance(FRAME);
    }

    let slid = position(&physics, hero);
    assert!((slid.x - 1.0).abs() < NEAR && slid.y > 2.8, "{slid:?}");
    assert!(physics.surfaces(hero).wall);
}

#[test]
fn up_is_against_gravity_for_characters_too() {
    let mut physics = Physics2d::new(Vec2::new(0.0, 9.81));
    add(&mut physics, &block(Vec2::new(20.0, 1.0)), 0.0, 0.5);
    let hero = add(&mut physics, &character(), 0.0, -2.0);

    walk(&mut physics, hero, 0.0, 2 * SECOND);

    assert_eq!(physics.surfaces(hero), FLOOR);
}

#[test]
fn gravity_scale_and_sensors_are_followed() {
    let mut physics = world_with_floor();
    let mut floating = character();
    floating.gravity_scale = 0.0;
    let mut ghost = character();
    ghost.is_sensor = true;
    let floating = add(&mut physics, &floating, 0.0, 5.0);
    let ghost = add(&mut physics, &ghost, 5.0, 5.0);

    walk(&mut physics, floating, 0.0, 2 * SECOND);

    assert_eq!(position(&physics, floating), Vec2::new(0.0, 5.0));
    assert!(position(&physics, ghost).y < -5.0);
}

#[test]
fn touching_a_floor_and_a_coin_is_reported_once() {
    let mut physics = Physics2d::default();
    let floor = add(&mut physics, &block(Vec2::new(100.0, 1.0)), 0.0, -0.5);
    let mut coin = block(Vec2::ONE);
    coin.is_sensor = true;
    let coin = add(&mut physics, &coin, 3.0, 1.0);
    let hero = add(&mut physics, &character(), 0.0, 2.0);

    let mut contacts = Vec::new();
    for _ in 0..2 * SECOND {
        walk(&mut physics, hero, 4.0, 1);
        contacts.extend(
            physics
                .contacts()
                .iter()
                .filter_map(|contact| Some((contact.other(hero)?, contact.phase))),
        );
    }

    assert_eq!(
        contacts,
        [
            (floor, ContactPhase::Started),
            (coin, ContactPhase::Started),
            (coin, ContactPhase::Ended),
        ]
    );
}

#[test]
fn characters_stop_each_other_and_walk_away() {
    let mut physics = world_with_floor();
    let left = add(&mut physics, &character(), -2.0, 1.02);
    let right = add(&mut physics, &character(), 2.0, 1.02);

    for _ in 0..SECOND {
        for (body, speed) in [(left, 3.0), (right, -3.0)] {
            let fall = physics.velocity(body).unwrap().y;
            physics.set_velocity(body, Vec2::new(speed, fall));
        }
        physics.advance(FRAME);
    }
    let apart = position(&physics, right).x - position(&physics, left).x;
    assert!((1.0..1.1).contains(&apart), "{apart}");
    assert!(physics.surfaces(left).wall && physics.surfaces(right).wall);

    let met_at = position(&physics, left).x;
    walk(&mut physics, right, 0.0, 1);
    for _ in 0..SECOND {
        let fall = physics.velocity(left).unwrap().y;
        physics.set_velocity(left, Vec2::new(-3.0, fall));
        walk(&mut physics, right, 0.0, 1);
    }
    let left_at = position(&physics, left).x;
    assert!((met_at - left_at - 3.0).abs() < 0.1, "{met_at} {left_at}");
}

#[test]
fn dynamic_bodies_still_move_and_rest_on_characters() {
    let mut physics = world_with_floor();
    let mut wide = character();
    wide.shape = Shape2d::rectangle(Vec2::new(2.0, 1.0)).unwrap();
    let hero = add(&mut physics, &wide, 0.0, 0.52);
    let crate_ = BodySettings::new(
        BodyKind::Dynamic,
        Shape2d::rectangle(Vec2::new(0.5, 0.5)).unwrap(),
    );
    let crate_ = add(&mut physics, &crate_, 0.0, 3.0);

    walk(&mut physics, hero, 0.0, 3 * SECOND);

    let rest = position(&physics, crate_);
    assert!((rest.y - 1.25).abs() < 0.06, "{rest:?}");
    let hero = position(&physics, hero);
    assert!((hero.y - 0.5).abs() < NEAR, "{hero:?}");
}

#[test]
fn a_teleported_character_moves_on_from_there() {
    let mut physics = world_with_floor();
    let hero = add(&mut physics, &character(), 0.0, 1.02);
    walk(&mut physics, hero, 0.0, 10);

    physics.set_position(hero, Vec2::new(20.0, 4.0));
    walk(&mut physics, hero, 0.0, 2 * SECOND);

    let landed = position(&physics, hero);
    assert!((landed.x - 20.0).abs() < 1e-3 && (landed.y - 1.0).abs() < NEAR);
}

/// A world with a floor tilted by `degrees` through the origin, rising to
/// the right.
fn world_with_slope(degrees: f32) -> Physics2d {
    let mut physics = Physics2d::default();
    let tilt = degrees.to_radians();
    let under = Vec2::new(tilt.sin(), -tilt.cos()) * 0.5;
    physics
        .add_body(&block(Vec2::new(200.0, 1.0)), under, tilt)
        .unwrap();
    physics
}

#[test]
fn a_character_stands_on_a_slope_and_climbs_it_at_its_speed() {
    let mut physics = world_with_slope(30.0);
    let hero = add(&mut physics, &character(), 0.0, 2.0);
    walk(&mut physics, hero, 0.0, SECOND);
    let stood = position(&physics, hero);

    walk(&mut physics, hero, 0.0, 2 * SECOND);
    let still = position(&physics, hero);
    assert!((still - stood).length() < 1e-3, "{stood:?} {still:?}");
    assert_eq!(physics.surfaces(hero), FLOOR);

    walk(&mut physics, hero, 3.0, SECOND);
    let climbed = position(&physics, hero) - still;
    assert!((climbed.x - 3.0).abs() < 0.02, "{climbed:?}");
    assert!((climbed.y - 3.0 * 30.0_f32.to_radians().tan()).abs() < 0.03);
    assert_eq!(physics.surfaces(hero), FLOOR);
}

#[test]
fn a_character_slides_down_a_steep_slope_and_cannot_climb_it() {
    let mut physics = world_with_slope(60.0);
    let hero = add(&mut physics, &character(), 0.0, 3.0);

    walk(&mut physics, hero, 3.0, 2 * SECOND);

    let slid = position(&physics, hero);
    assert!(slid.y < 0.0, "{slid:?}");
    let surfaces = physics.surfaces(hero);
    assert!(surfaces.wall && !surfaces.floor, "{surfaces:?}");
}

#[test]
fn characters_never_end_inside_what_they_run_into() {
    /// Speeds the hero is thrown at, in no pattern a level repeats.
    const SPEEDS: [f32; 7] = [-23.0, 11.0, -3.0, 41.0, 5.0, -17.0, 29.0];
    let mut physics = Physics2d::default();
    // A closed room, 20 by 10, with blocks inside.
    let solids = [
        (Vec2::new(0.0, -0.5), Vec2::new(22.0, 1.0)),
        (Vec2::new(0.0, 10.5), Vec2::new(22.0, 1.0)),
        (Vec2::new(-10.5, 5.0), Vec2::new(1.0, 12.0)),
        (Vec2::new(10.5, 5.0), Vec2::new(1.0, 12.0)),
        (Vec2::new(-4.0, 1.0), Vec2::new(2.0, 2.0)),
        (Vec2::new(4.0, 4.0), Vec2::new(3.0, 1.0)),
        (Vec2::new(0.0, 7.0), Vec2::new(1.0, 1.0)),
    ];
    for (center, size) in solids {
        add(&mut physics, &block(size), center.x, center.y);
    }
    let size = Vec2::new(0.8, 1.6);
    let settings = BodySettings::new(BodyKind::Character, Shape2d::rectangle(size).unwrap());
    let hero = add(&mut physics, &settings, 0.0, 2.0);

    for turn in 0..400 {
        let speed = Vec2::new(SPEEDS[turn % 7], SPEEDS[(turn / 7 + 3) % 7]);
        for _ in 0..9 {
            physics.set_velocity(hero, speed);
            physics.advance(FRAME);
            let at = position(&physics, hero);
            for (center, solid) in solids {
                let apart = Vec2::new((at.x - center.x).abs(), (at.y - center.y).abs())
                    - (size + solid) * 0.5;
                assert!(
                    apart.x.max(apart.y) > 0.0,
                    "at {at:?}, inside the block at {center:?}"
                );
            }
        }
    }
}

fn character_3d() -> BodySettings<Shape3d> {
    BodySettings::new(BodyKind::Character, Shape3d::capsule(2.0, 0.5).unwrap())
}

fn box_3d(size: Vec3) -> BodySettings<Shape3d> {
    BodySettings::new(BodyKind::Static, Shape3d::cuboid(size).unwrap())
}

fn add_3d(physics: &mut Physics3d, settings: &BodySettings<Shape3d>, position: Vec3) -> BodyId3d {
    physics
        .add_body(settings, position, Quat::IDENTITY)
        .unwrap()
}

/// A world with a wide floor whose top is at height 0.
fn world_with_floor_3d() -> Physics3d {
    let mut physics = Physics3d::default();
    let floor = box_3d(Vec3::new(100.0, 1.0, 100.0));
    add_3d(&mut physics, &floor, Vec3::new(0.0, -0.5, 0.0));
    physics
}

fn walk_3d(physics: &mut Physics3d, body: BodyId3d, x: f32, z: f32, frames: usize) {
    for _ in 0..frames {
        let fall = physics.velocity(body).unwrap().y;
        physics.set_velocity(body, Vec3::new(x, fall, z));
        physics.advance(FRAME);
    }
}

#[test]
fn a_3d_character_falls_walks_and_jumps() {
    let mut physics = world_with_floor_3d();
    let hero = add_3d(&mut physics, &character_3d(), Vec3::new(0.0, 3.0, 0.0));
    walk_3d(&mut physics, hero, 0.0, 0.0, 2 * SECOND);
    assert_eq!(physics.surfaces(hero), FLOOR);

    walk_3d(&mut physics, hero, 3.0, -4.0, SECOND);
    let walked = physics.position(hero).unwrap();
    assert!(
        (walked - Vec3::new(3.0, 1.0, -4.0)).length() < 0.05,
        "{walked:?}"
    );
    assert_eq!(physics.surfaces(hero), FLOOR);

    physics.set_velocity(hero, Vec3::new(0.0, 5.0, 0.0));
    walk_3d(&mut physics, hero, 0.0, 0.0, SECOND / 4);
    assert_eq!(physics.surfaces(hero), Surfaces::default());
    assert!(physics.position(hero).unwrap().y > 1.5);
    walk_3d(&mut physics, hero, 0.0, 0.0, 2 * SECOND);
    assert_eq!(physics.surfaces(hero), FLOOR);
}

#[test]
fn a_3d_character_slides_along_a_wall() {
    let mut physics = world_with_floor_3d();
    let wall = box_3d(Vec3::new(1.0, 10.0, 100.0));
    add_3d(&mut physics, &wall, Vec3::new(2.0, 5.0, 0.0));
    let hero = add_3d(&mut physics, &character_3d(), Vec3::new(0.0, 1.02, 0.0));

    walk_3d(&mut physics, hero, 3.0, 3.0, 2 * SECOND);

    let slid = physics.position(hero).unwrap();
    assert!((slid.x - 1.0).abs() < NEAR, "{slid:?}");
    assert!((slid.z - 6.0).abs() < 0.2, "{slid:?}");
    let surfaces = physics.surfaces(hero);
    assert!(surfaces.wall && surfaces.floor, "{surfaces:?}");
}

#[test]
fn a_3d_character_walks_on_the_triangles_of_a_mesh() {
    let corners = vec![
        Vec3::new(-10.0, 0.0, -10.0),
        Vec3::new(10.0, 0.0, -10.0),
        Vec3::new(10.0, 0.0, 10.0),
        Vec3::new(-10.0, 0.0, 10.0),
    ];
    let ground = TriangleMesh::new(corners, vec![[0, 2, 1], [0, 3, 2]]).unwrap();
    let mut physics = Physics3d::default();
    let settings = BodySettings::new(BodyKind::Static, Shape3d::mesh());
    physics
        .add_mesh_body(&settings, &ground, Vec3::ONE, Vec3::ZERO, Quat::IDENTITY)
        .unwrap();
    let hero = add_3d(&mut physics, &character_3d(), Vec3::new(-4.0, 1.5, -4.0));
    walk_3d(&mut physics, hero, 0.0, 0.0, SECOND);

    walk_3d(&mut physics, hero, 4.0, 4.0, 2 * SECOND);

    let walked = physics.position(hero).unwrap();
    assert!(
        (walked - Vec3::new(4.0, 1.0, 4.0)).length() < 0.1,
        "{walked:?}"
    );
    assert_eq!(physics.surfaces(hero), FLOOR);
}

#[test]
fn a_3d_character_with_a_mesh_uses_the_hull_around_it() {
    let corners = vec![
        Vec3::new(0.0, 1.0, 0.0),
        Vec3::new(1.0, -1.0, 1.0),
        Vec3::new(-1.0, -1.0, 1.0),
        Vec3::new(0.0, -1.0, -1.0),
    ];
    let faces = vec![[0, 2, 1], [0, 1, 3], [0, 3, 2], [1, 2, 3]];
    let pyramid = TriangleMesh::new(corners, faces).unwrap();
    let mut physics = world_with_floor_3d();
    let settings = BodySettings::new(BodyKind::Character, Shape3d::mesh());
    let hero = physics
        .add_mesh_body(
            &settings,
            &pyramid,
            Vec3::ONE,
            Vec3::new(0.0, 3.0, 0.0),
            Quat::IDENTITY,
        )
        .unwrap();
    physics.set_mesh(hero, &pyramid, Vec3::ONE).unwrap();

    walk_3d(&mut physics, hero, 0.0, 0.0, 2 * SECOND);

    assert!((physics.position(hero).unwrap().y - 1.0).abs() < NEAR);
}
