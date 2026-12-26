//! How character bodies move: along the velocity the game gives them,
//! sliding along what they meet, climbing steps, riding platforms and
//! pushing what can be pushed.
//!
//! Rapier sees a character as a kinematic body, which goes through
//! everything. Before each step, its velocity (with gravity) is turned
//! into the movement that fits between the other bodies (see [`walker`]),
//! and that movement is what the kinematic body does in the step.

mod walker;

pub(crate) use walker::CONTACT_SKIN;
use walker::{GAP, TINY};

/// The characters of one flavor of rapier (2D or 3D), which only differ in
/// their vectors.
macro_rules! characters_of {
    ($module:ident, $walker:ident, $rapier:ident) => {
        pub(crate) mod $module {
            use std::collections::HashMap;

            use $rapier::prelude::{
                Collider, PhysicsWorld, Pose, QueryFilter, RigidBodyHandle, Vector,
            };

            use super::walker::$walker::{Nearby, Plane, Walker, way_out};
            use super::{GAP, TINY};
            use crate::surface::Surface;
            use crate::{BodySettings, FIXED_STEP, Surfaces};

            /// How a character moves.
            struct Motion {
                /// The steepest slope it stands on, in radians.
                max_slope: f32,
                /// The highest step it climbs.
                step_height: f32,
                /// What the game gave it, plus gravity, less what the
                /// surfaces it met took away. On a platform, over it.
                velocity: Vector,
                /// What it met in the last step.
                surfaces: Surfaces,
                /// The body it stood on after the last step.
                ground: Option<RigidBodyHandle>,
                /// Where the next step takes it.
                movement: Vector,
                /// What it pushes in the next step.
                pushes: Vec<Push>,
                /// Whether a step ran since it was added.
                is_settled: bool,
            }

            /// An impulse a character gives to a body at a point.
            struct Push {
                body: RigidBodyHandle,
                impulse: Vector,
                point: Vector,
            }

            /// A platform that moves under a character.
            struct Ride<'a> {
                collider: &'a Collider,
                /// Where the collider will be after the step.
                next: Pose,
                /// How far the step takes who stands there.
                carry: Vector,
            }

            /// The characters of a world, by their body.
            #[derive(Default)]
            pub(crate) struct Characters {
                motions: HashMap<RigidBodyHandle, Motion>,
                nearby: Nearby,
            }

            impl Characters {
                /// Records that `body` is a character as `settings` say,
                /// at rest.
                pub(crate) fn add<Shape>(
                    &mut self,
                    body: RigidBodyHandle,
                    settings: &BodySettings<Shape>,
                ) {
                    let motion = Motion {
                        max_slope: settings.max_slope,
                        step_height: settings.step_height,
                        velocity: Vector::ZERO,
                        surfaces: Surfaces::default(),
                        ground: None,
                        movement: Vector::ZERO,
                        pushes: Vec::new(),
                        is_settled: false,
                    };
                    self.motions.insert(body, motion);
                }

                pub(crate) fn remove(&mut self, body: RigidBodyHandle) {
                    self.motions.remove(&body);
                }

                /// The velocity of `body`, if it is a character.
                pub(crate) fn velocity(&self, body: RigidBodyHandle) -> Option<Vector> {
                    self.motions.get(&body).map(|motion| motion.velocity)
                }

                /// The velocity of `body` to change, if it is a character.
                pub(crate) fn velocity_mut(
                    &mut self,
                    body: RigidBodyHandle,
                ) -> Option<&mut Vector> {
                    self.motions
                        .get_mut(&body)
                        .map(|motion| &mut motion.velocity)
                }

                /// What `body` met in the last step, if it is a character.
                pub(crate) fn surfaces(&self, body: RigidBodyHandle) -> Option<Surfaces> {
                    self.motions.get(&body).map(|motion| motion.surfaces)
                }

                /// Prepares the characters for the next step of `world`,
                /// where `up` is against gravity.
                ///
                /// All of them look at the world as the last step left it,
                /// so their order does not matter.
                pub(crate) fn prepare_step(&mut self, world: &mut PhysicsWorld, up: Vector) {
                    let Self { motions, nearby } = self;
                    for (&body, motion) in &mut *motions {
                        // Rapier finds a body only after a step with it: a
                        // character added with its floor would sink in it.
                        if motion.is_settled {
                            motion.plan(world, body, up, nearby);
                        }
                        motion.is_settled = true;
                    }
                    for (&body, motion) in motions {
                        for push in motion.pushes.drain(..) {
                            if let Some(pushed) = world.bodies.get_mut(push.body) {
                                pushed.apply_impulse_at_point(push.impulse, push.point, true);
                            }
                        }
                        if let Some(body) = world.bodies.get_mut(body) {
                            body.set_linvel(motion.movement / FIXED_STEP, true);
                        }
                    }
                }
            }

            impl Motion {
                /// Finds where a step takes the character `body`, and what
                /// it meets on the way.
                fn plan(
                    &mut self,
                    world: &PhysicsWorld,
                    body: RigidBodyHandle,
                    up: Vector,
                    nearby: &mut Nearby,
                ) {
                    let Some(rigid) = world.bodies.get(body) else {
                        return;
                    };
                    let Some(collider) = collider_of(world, body) else {
                        return;
                    };
                    self.velocity += world.gravity * rigid.gravity_scale() * FIXED_STEP;
                    let wanted = self.velocity * FIXED_STEP;
                    if collider.is_sensor() {
                        self.movement = wanted;
                        return;
                    }
                    // The body may have been moved since the last step, and
                    // its collider only follows it in the next one.
                    let pose = collider
                        .position_wrt_parent()
                        .map_or(*rigid.position(), |offset| *rigid.position() * *offset);
                    let ground = self.ground.take();
                    let ride = ground.and_then(|ground| ride_on(world, ground, pose.translation));
                    let not_platform = |handle, _: &Collider| {
                        ride.is_none()
                            || world.colliders.get(handle).and_then(Collider::parent) != ground
                    };
                    let others = world.query_pipeline_with_filter(
                        QueryFilter::default()
                            .exclude_rigid_body(body)
                            .exclude_sensors()
                            .predicate(&not_platform),
                    );
                    let mut walker = Walker {
                        others,
                        platform: None,
                        shape: collider.shape(),
                        pose,
                        up,
                        floor_cosine: self.max_slope.cos(),
                        step_height: self.step_height,
                    };
                    let mut carried = Vector::ZERO;
                    if let Some(ride) = &ride {
                        carried = walker.walk(ride.carry, false, 0.0, nearby).moved;
                        walker.pose = Pose::from_translation(carried) * pose;
                        walker.platform = Some((ride.collider, ride.next));
                    }
                    // Who goes up jumps, or was thrown: it leaves the floor.
                    let keeps_floor = ground.is_some() && self.velocity.dot(up) <= 0.0;
                    let walk = walker.walk(wanted, keeps_floor, self.drop(wanted, up), nearby);
                    self.movement = carried + walk.moved;
                    self.surfaces = Surfaces::default();
                    if let Some(floor) = walk.floor {
                        self.surfaces.floor = true;
                        self.ground = floor;
                        self.velocity -= up * self.velocity.dot(up).min(0.0);
                    }
                    for plane in walk.stops(nearby) {
                        self.meet(world, plane, collider.mass(), up);
                    }
                    if let Some(ride) = &ride
                        && self.ground.is_none()
                    {
                        // It leaves the platform as fast as it was carried.
                        self.velocity += ride.carry / FIXED_STEP;
                    }
                }

                /// How far under the character its floor may be after a step
                /// that wants to go to `wanted`: the end of a step, or of
                /// the steepest slope.
                fn drop(&self, wanted: Vector, up: Vector) -> f32 {
                    let level = (wanted - up * wanted.dot(up)).length();
                    self.step_height.max(level * self.max_slope.tan()) + GAP
                }

                /// Takes from the character of `mass` what `plane`, which
                /// is in its way, stops; and pushes its body, if it can be.
                fn meet(&mut self, world: &PhysicsWorld, plane: &Plane, mass: f32, up: Vector) {
                    match plane.surface {
                        Surface::Floor => {
                            self.surfaces.floor = true;
                            self.ground = self.ground.or(plane.body);
                        }
                        Surface::Wall => self.surfaces.wall = true,
                        Surface::Ceiling => self.surfaces.ceiling = true,
                    }
                    // What moves away lets the character follow it.
                    let mut follows = Vector::ZERO;
                    if let Some(handle) = plane.body
                        && let Some(body) = world.bodies.get(handle)
                        && body.is_dynamic()
                    {
                        let along = body.velocity_at_point(plane.point).dot(plane.normal);
                        let faster = along - self.velocity.dot(plane.normal);
                        if faster > TINY {
                            let shared = faster * mass / (mass + body.mass());
                            self.pushes.push(Push {
                                body: handle,
                                impulse: -plane.normal * shared * body.mass(),
                                point: plane.point,
                            });
                            if plane.surface == Surface::Wall {
                                follows = plane.normal * (along - shared).min(0.0);
                            }
                        }
                    }
                    self.velocity =
                        after_meeting(self.velocity - follows, plane.surface, plane.normal, up)
                            + follows;
                }
            }

            /// How `ground` carries who stands on it `at` a place, if it is a
            /// platform that moves.
            fn ride_on(
                world: &PhysicsWorld,
                ground: RigidBodyHandle,
                at: Vector,
            ) -> Option<Ride<'_>> {
                let body = world
                    .bodies
                    .get(ground)
                    .filter(|body| body.is_kinematic())?;
                let collider = collider_of(world, ground)?;
                let next = body.predict_position_using_velocity(FIXED_STEP);
                let carry = next * (body.position().inverse() * at) - at;
                let offset = collider.position_wrt_parent().copied();
                (next != *body.position()).then(|| Ride {
                    collider,
                    next: offset.map_or(next, |offset| next * offset),
                    carry,
                })
            }

            /// The collider of `body`; each body has one.
            pub(crate) fn collider_of(
                world: &PhysicsWorld,
                body: RigidBodyHandle,
            ) -> Option<&Collider> {
                let &collider = world.bodies.get(body)?.colliders().first()?;
                world.colliders.get(collider)
            }

            /// What is left of `velocity` after meeting a `surface` that
            /// pushes along `normal`. Floors only stop the fall and
            /// ceilings the rise, so slopes do not slow down who walks on
            /// them; walls only change what goes sideways.
            fn after_meeting(
                velocity: Vector,
                surface: Surface,
                normal: Vector,
                up: Vector,
            ) -> Vector {
                let into = velocity.dot(normal);
                if into >= 0.0 {
                    return velocity;
                }
                let rise = velocity.dot(up);
                match surface {
                    Surface::Floor => velocity - up * rise.min(0.0),
                    Surface::Ceiling => velocity - up * rise.max(0.0),
                    Surface::Wall => velocity - way_out(surface, normal, up) * into,
                }
            }

            #[cfg(test)]
            mod tests {
                use super::*;

                fn assert_near(actual: Vector, expected: Vector) {
                    assert!((actual - expected).length() < 1e-5, "{actual:?}");
                }

                #[test]
                fn floors_stop_the_fall_and_keep_the_walk() {
                    let slope = (Vector::Y * 2.0 - Vector::X).normalize();
                    let walk = Vector::X * 3.0;

                    let left = after_meeting(walk - Vector::Y, Surface::Floor, slope, Vector::Y);

                    assert_near(left, walk);
                }

                #[test]
                fn ceilings_stop_the_rise() {
                    let left = after_meeting(
                        Vector::X + Vector::Y * 5.0,
                        Surface::Ceiling,
                        -Vector::Y,
                        Vector::Y,
                    );

                    assert_near(left, Vector::X);
                }

                #[test]
                fn walls_stop_what_goes_into_them_without_lifting() {
                    let wall = -Vector::X;
                    let steep = (Vector::Y - Vector::X * 2.0).normalize();

                    let falling =
                        after_meeting(Vector::X - Vector::Y, Surface::Wall, wall, Vector::Y);
                    let climbing = after_meeting(Vector::X * 4.0, Surface::Wall, steep, Vector::Y);

                    assert_near(falling, -Vector::Y);
                    assert_near(climbing, Vector::ZERO);
                }

                #[test]
                fn leaving_a_surface_loses_nothing() {
                    let jump = Vector::X + Vector::Y * 7.0;

                    assert_near(
                        after_meeting(jump, Surface::Floor, Vector::Y, Vector::Y),
                        jump,
                    );
                }
            }
        }
    };
}

characters_of!(characters_2d, walker_2d, rapier2d);
characters_of!(characters_3d, walker_3d, rapier3d);

#[cfg(test)]
mod ground_tests;
#[cfg(test)]
mod tests;
