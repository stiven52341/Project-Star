//! How character bodies move: along the velocity the game gives them,
//! sliding along what they meet.
//!
//! Rapier sees a character as a kinematic body, which goes through
//! everything. Before each step, its velocity (with gravity) is turned
//! into the movement that fits between the other bodies, and that movement
//! is what the kinematic body does in the step.
//!
//! To find it, the character takes what is right next to it as planes it
//! cannot cross, looks for the place closest to where it wants to go that
//! respects them, goes there until something new is in the way, and starts
//! again from that point. Rapier's own character controller is not used:
//! it loses speed on the seams of a floor, sinks into the corner of a
//! floor and a wall, and does not come out of what it starts inside.

/// How far a character stays from what it meets, in world units: without a
/// gap it would start each step already colliding.
const GAP: f32 = 0.01;
/// How far from a character its contacts are noticed: more than the gap,
/// which rounding makes a little wider.
pub(crate) const CONTACT_SKIN: f32 = 1.5 * GAP;
/// How far from a character something is a plane it cannot cross. What is
/// farther is found on the way.
const REACH: f32 = 2.0 * GAP;
/// How close to something new a character goes before looking around again.
const NEAREST: f32 = 0.5 * GAP;
/// Most times a character looks around in a step: a corner takes three.
const MAX_LOOKS: usize = 6;
/// Most rounds over the planes to find a place that respects them all.
const MAX_ROUNDS: usize = 16;
/// A distance too small to matter, in world units.
const TINY: f32 = 1e-5;

/// The characters of one flavor of rapier (2D or 3D), which only differ in
/// their vectors.
macro_rules! characters_of {
    ($module:ident, $rapier:ident) => {
        pub(crate) mod $module {
            use std::collections::HashMap;

            use $rapier::geometry::BoundingVolume as _;
            use $rapier::parry::query::{
                DefaultQueryDispatcher, PersistentQueryDispatcher as _, ShapeCastOptions,
            };
            use $rapier::prelude::{
                Collider, ContactManifold, PhysicsWorld, Pose, QueryFilter, QueryPipeline,
                RigidBodyHandle, Shape, Vector,
            };

            use super::{GAP, MAX_LOOKS, MAX_ROUNDS, NEAREST, REACH, TINY};
            use crate::surface::Surface;
            use crate::{FIXED_STEP, Surfaces};

            /// How a character moves.
            #[derive(Default)]
            struct Motion {
                /// What the game gave it, plus gravity, less what the
                /// surfaces it met took away.
                velocity: Vector,
                /// What it met in the last step.
                surfaces: Surfaces,
                /// Where the next step takes it.
                movement: Vector,
                /// Whether a step ran since it was added.
                is_settled: bool,
            }

            /// The characters of a world, by their body.
            #[derive(Default)]
            pub(crate) struct Characters {
                motions: HashMap<RigidBodyHandle, Motion>,
                nearby: Nearby,
            }

            impl Characters {
                /// Records that `body` is a character, at rest.
                pub(crate) fn add(&mut self, body: RigidBodyHandle) {
                    self.motions.insert(body, Motion::default());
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
                    for (&body, motion) in &*motions {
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
                    self.surfaces = Surfaces::default();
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
                    let others = world.query_pipeline_with_filter(
                        QueryFilter::default()
                            .exclude_rigid_body(body)
                            .exclude_sensors(),
                    );
                    let walker = Walker {
                        others,
                        shape: collider.shape(),
                        pose,
                        up,
                    };
                    self.movement = walker.walk(wanted, nearby);
                    let missed = wanted - self.movement;
                    for plane in &nearby.planes {
                        if plane.stops(self.movement, missed) {
                            self.surfaces.add(plane.normal.dot(up));
                            self.velocity = after_meeting(self.velocity, plane.normal, up);
                        }
                    }
                }
            }

            /// A side of something next to a character, which it cannot
            /// cross.
            struct Plane {
                /// Away from the thing, toward the character.
                normal: Vector,
                /// Where the character moves to leave it.
                way_out: Vector,
                /// How far the character may still move toward it from the
                /// start of its step; negative if it must move away.
                room: f32,
                /// How far it moved the character along `way_out`.
                push: f32,
            }

            impl Plane {
                fn new(normal: Vector, way_out: Vector, room: f32) -> Self {
                    Self {
                        normal,
                        way_out,
                        room,
                        push: 0.0,
                    }
                }

                /// How far a character moved by `movement` is from it.
                fn distance(&self, movement: Vector) -> f32 {
                    self.normal.dot(movement) + self.room
                }

                /// Whether a character that ended at `movement` missed
                /// some of its way because of it.
                fn stops(&self, movement: Vector, missed: Vector) -> bool {
                    self.distance(movement) < GAP / 2.0 && missed.dot(self.normal) < -TINY
                }
            }

            /// What is next to a character, with its memory kept from one
            /// look to the next.
            #[derive(Default)]
            struct Nearby {
                planes: Vec<Plane>,
                manifolds: Vec<ContactManifold>,
            }

            /// A character about to move among the `others`.
            struct Walker<'a> {
                others: QueryPipeline<'a>,
                shape: &'a dyn Shape,
                pose: Pose,
                up: Vector,
            }

            impl Walker<'_> {
                /// The movement closest to `wanted` that fits, leaving in
                /// `nearby` what is next to where it ends.
                fn walk(&self, wanted: Vector, nearby: &mut Nearby) -> Vector {
                    let mut moved = Vector::ZERO;
                    for _ in 0..MAX_LOOKS {
                        self.look_around(moved, nearby);
                        let way = closest_allowed(wanted, &mut nearby.planes) - moved;
                        if way.length() < TINY {
                            return moved;
                        }
                        moved += way * self.free_part(moved, way);
                    }
                    self.look_around(moved, nearby);
                    moved
                }

                fn pose_after(&self, moved: Vector) -> Pose {
                    Pose::from_translation(moved) * self.pose
                }

                /// How much of `way`, from 0 to 1, is free from `moved` on.
                fn free_part(&self, moved: Vector, way: Vector) -> f32 {
                    let options = ShapeCastOptions {
                        max_time_of_impact: 1.0,
                        target_distance: NEAREST,
                        stop_at_penetration: false,
                        compute_impact_geometry_on_penetration: true,
                    };
                    self.others
                        .cast_shape(&self.pose_after(moved), way, self.shape, options)
                        .map_or(1.0, |(_, hit)| hit.time_of_impact.clamp(0.0, 1.0))
                }

                /// Fills `nearby` with the planes next to the character
                /// once it `moved`.
                fn look_around(&self, moved: Vector, nearby: &mut Nearby) {
                    let Nearby { planes, manifolds } = nearby;
                    planes.clear();
                    let pose = self.pose_after(moved);
                    let around = self.shape.compute_aabb(&pose).loosened(REACH);
                    for (_, other) in self.others.intersect_aabb_conservative(around) {
                        manifolds.clear();
                        // Shapes rapier cannot compare touch nothing.
                        let _ = DefaultQueryDispatcher.contact_manifolds(
                            &pose.inv_mul(other.position()),
                            self.shape,
                            other.shape(),
                            REACH,
                            manifolds,
                            &mut None,
                        );
                        for manifold in &*manifolds {
                            let distance = manifold
                                .points
                                .iter()
                                .map(|point| point.dist)
                                .fold(f32::INFINITY, f32::min);
                            if distance <= REACH {
                                let normal = -(pose.rotation * manifold.local_n1);
                                let room = distance - GAP - normal.dot(moved);
                                planes.push(Plane::new(normal, way_out(normal, self.up), room));
                            }
                        }
                    }
                }
            }

            /// Where a surface that pushes along `normal` sends who goes
            /// into it, by one unit along the normal.
            ///
            /// Floors send straight up, so standing on a slope does not
            /// slide and walking on it does not slow down; walls send
            /// sideways, so walking into a steep slope does not climb it
            /// and falling on it slides down.
            fn way_out(normal: Vector, up: Vector) -> Vector {
                let upness = normal.dot(up);
                match Surface::facing(upness) {
                    Surface::Floor => up / upness,
                    Surface::Ceiling => normal,
                    Surface::Wall => {
                        let level = normal - up * upness;
                        level / level.length_squared()
                    }
                }
            }

            /// The movement closest to `wanted` that crosses none of the
            /// `planes`: each one in turn pushes it out, or takes back what
            /// it pushed when others already did.
            fn closest_allowed(wanted: Vector, planes: &mut [Plane]) -> Vector {
                let mut movement = wanted;
                for _ in 0..MAX_ROUNDS {
                    let mut change = 0.0_f32;
                    for plane in &mut *planes {
                        let push = (plane.push - plane.distance(movement)).max(0.0);
                        let more = push - plane.push;
                        movement += plane.way_out * more;
                        plane.push = push;
                        change = change.max(more.abs());
                    }
                    if change < TINY / 10.0 {
                        break;
                    }
                }
                movement
            }

            /// The collider of `body`; each body has one.
            pub(crate) fn collider_of(
                world: &PhysicsWorld,
                body: RigidBodyHandle,
            ) -> Option<&Collider> {
                let &collider = world.bodies.get(body)?.colliders().first()?;
                world.colliders.get(collider)
            }

            /// What is left of `velocity` after meeting a surface that
            /// pushes along `normal`. Floors only stop the fall and
            /// ceilings the rise, so slopes do not slow down who walks on
            /// them; walls only change what goes sideways.
            fn after_meeting(velocity: Vector, normal: Vector, up: Vector) -> Vector {
                let into = velocity.dot(normal);
                if into >= 0.0 {
                    return velocity;
                }
                let rise = velocity.dot(up);
                match Surface::facing(normal.dot(up)) {
                    Surface::Floor => velocity - up * rise.min(0.0),
                    Surface::Ceiling => velocity - up * rise.max(0.0),
                    Surface::Wall => velocity - way_out(normal, up) * into,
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

                    let left = after_meeting(walk - Vector::Y, slope, Vector::Y);

                    assert_near(left, walk);
                }

                #[test]
                fn ceilings_stop_the_rise() {
                    let left = after_meeting(Vector::X + Vector::Y * 5.0, -Vector::Y, Vector::Y);

                    assert_near(left, Vector::X);
                }

                #[test]
                fn walls_stop_what_goes_into_them_without_lifting() {
                    let wall = -Vector::X;
                    let steep = (Vector::Y - Vector::X * 2.0).normalize();

                    let falling = after_meeting(Vector::X - Vector::Y, wall, Vector::Y);
                    let climbing = after_meeting(Vector::X * 4.0, steep, Vector::Y);

                    assert_near(falling, -Vector::Y);
                    assert_near(climbing, Vector::ZERO);
                }

                #[test]
                fn leaving_a_surface_loses_nothing() {
                    let jump = Vector::X + Vector::Y * 7.0;

                    assert_near(after_meeting(jump, Vector::Y, Vector::Y), jump);
                }
            }
        }
    };
}

characters_of!(characters_2d, rapier2d);
characters_of!(characters_3d, rapier3d);

#[cfg(test)]
mod tests;
