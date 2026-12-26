//! The way a character finds among what is around it.
//!
//! It takes what is right next to it as planes it cannot cross, looks for
//! the place closest to where it wants to go that respects them, goes
//! there until something new is in the way, and starts again from that
//! point. A low step in the way is climbed at once, and who was on a floor
//! goes back down to it. Rapier's own character controller is not used: it
//! loses speed on the seams of a floor, sinks into the corner of a floor
//! and a wall, and does not come out of what it starts inside.

/// How far a character stays from what it meets, in world units: without a
/// gap it would start each step already colliding.
pub(super) const GAP: f32 = 0.01;
/// How far from a character its contacts are noticed: more than the gap,
/// which rounding makes a little wider.
pub(crate) const CONTACT_SKIN: f32 = 1.5 * GAP;
/// How far from a character something is a plane it cannot cross. What is
/// farther is found on the way.
const REACH: f32 = 2.0 * GAP;
/// How close to something new a character goes before looking around again.
const NEAREST: f32 = 0.5 * GAP;
/// The farthest a character is from what it touches: its gap, and what
/// rounding adds.
const TOUCHING: f32 = 1.5 * GAP;
/// How far past the edge of a step its top is looked for.
const STEP_PROBE: f32 = 2.0 * GAP;
/// Most times a character looks around in a step: a corner takes three.
const MAX_LOOKS: usize = 8;
/// Most rounds over the planes to find a place that respects them all.
const MAX_ROUNDS: usize = 16;
/// The cosine between the normals of two points of the same flat side.
const SAME_SIDE: f32 = 0.999;
/// A distance too small to matter, in world units.
pub(super) const TINY: f32 = 1e-5;

/// The walkers of one flavor of rapier (2D or 3D), which only differ in
/// their vectors.
macro_rules! walkers_of {
    ($module:ident, $rapier:ident) => {
        pub(in crate::character) mod $module {
            use $rapier::geometry::BoundingVolume as _;
            use $rapier::parry::query::{
                DefaultQueryDispatcher, PersistentQueryDispatcher as _, QueryDispatcher as _,
                ShapeCastOptions,
            };
            use $rapier::prelude::{
                Collider, ContactManifold, Pose, QueryFilterFlags, QueryPipeline, Ray,
                RigidBodyHandle, Shape, Vector,
            };

            use super::{
                CONTACT_SKIN, GAP, MAX_LOOKS, MAX_ROUNDS, NEAREST, REACH, SAME_SIDE, STEP_PROBE,
                TINY, TOUCHING,
            };
            use crate::surface::Surface;

            /// A side of something next to a character, which it cannot
            /// cross.
            pub(in crate::character) struct Plane {
                /// Away from the thing, toward the character.
                pub(in crate::character) normal: Vector,
                /// What it is for the character.
                pub(in crate::character) surface: Surface,
                /// The body it is a side of.
                pub(in crate::character) body: Option<RigidBodyHandle>,
                /// The middle of where they touch, in the world.
                pub(in crate::character) point: Vector,
                /// Where the character moves to leave it.
                way_out: Vector,
                /// How far the character may still move toward it from the
                /// start of its step; negative if it must move away.
                room: f32,
                /// How far it moved the character along `way_out`.
                push: f32,
            }

            impl Plane {
                /// How far a character moved by `movement` is from it.
                fn distance(&self, movement: Vector) -> f32 {
                    self.normal.dot(movement) + self.room
                }

                fn touches(&self, movement: Vector) -> bool {
                    self.distance(movement) < TOUCHING - GAP
                }

                /// Whether a character that ended at `movement` missed
                /// some of its way because of it.
                fn stops(&self, movement: Vector, missed: Vector) -> bool {
                    self.touches(movement) && missed.dot(self.normal) < -TINY
                }
            }

            /// What is next to a character, with its memory kept from one
            /// look to the next.
            #[derive(Default)]
            pub(in crate::character) struct Nearby {
                planes: Vec<Plane>,
                manifolds: Vec<ContactManifold>,
            }

            /// Where a character ends a step.
            pub(in crate::character) struct Walk {
                /// How far it moved.
                pub(in crate::character) moved: Vector,
                /// What it could not move of its way.
                missed: Vector,
                /// The body it was taken down to or lifted onto, if it is
                /// on a floor it did not run into.
                pub(in crate::character) floor: Option<Option<RigidBodyHandle>>,
            }

            impl Walk {
                /// The planes that kept the character from its way.
                pub(in crate::character) fn stops<'a>(
                    &self,
                    nearby: &'a Nearby,
                ) -> impl Iterator<Item = &'a Plane> {
                    let (moved, missed) = (self.moved, self.missed);
                    nearby
                        .planes
                        .iter()
                        .filter(move |plane| plane.stops(moved, missed))
                }
            }

            /// A character about to move.
            pub(in crate::character) struct Walker<'a> {
                /// What it may meet, without the platform under it.
                pub(in crate::character) others: QueryPipeline<'a>,
                /// The moving platform it stands on, where it will be at
                /// the end of the step.
                pub(in crate::character) platform: Option<(&'a Collider, Pose)>,
                pub(in crate::character) shape: &'a dyn Shape,
                pub(in crate::character) pose: Pose,
                pub(in crate::character) up: Vector,
                /// The cosine of its steepest floor.
                pub(in crate::character) floor_cosine: f32,
                /// The highest step it climbs.
                pub(in crate::character) step_height: f32,
            }

            impl Walker<'_> {
                /// The movement closest to `wanted` that fits, leaving in
                /// `nearby` what is next to where it ends. A character
                /// that `keeps_floor` climbs steps, and goes down to the
                /// floor that is up to `drop` under it.
                pub(in crate::character) fn walk(
                    &self,
                    wanted: Vector,
                    keeps_floor: bool,
                    drop: f32,
                    nearby: &mut Nearby,
                ) -> Walk {
                    let mut wanted = wanted;
                    let mut moved = Vector::ZERO;
                    for _ in 0..MAX_LOOKS {
                        self.look_around(moved, nearby);
                        if keeps_floor
                            && let Some(rise) = self.rise_of_step(moved, wanted, &nearby.planes)
                        {
                            moved += self.up * rise;
                            wanted += self.up * rise;
                            continue;
                        }
                        let way = closest_allowed(wanted, &mut nearby.planes) - moved;
                        if way.length() < TINY {
                            break;
                        }
                        moved += way * self.free_part(moved, way);
                    }
                    self.look_around(moved, nearby);
                    let mut floor = None;
                    if keeps_floor && let Some((lower, body)) = self.go_down(moved, drop, nearby) {
                        // Going down is not something it missed.
                        wanted += self.up * (lower - wanted).dot(self.up);
                        moved = lower;
                        floor = Some(body);
                    }
                    Walk {
                        moved,
                        missed: wanted - moved,
                        floor,
                    }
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
                    let pose = self.pose_after(moved);
                    let others = self
                        .others
                        .cast_shape(&pose, way, self.shape, options)
                        .map(|(_, hit)| hit);
                    let platform = self.platform.and_then(|(collider, at)| {
                        DefaultQueryDispatcher
                            .cast_shapes(
                                &pose.inv_mul(&at),
                                pose.rotation.inverse() * -way,
                                self.shape,
                                collider.shape(),
                                options,
                            )
                            .ok()
                            .flatten()
                    });
                    others
                        .into_iter()
                        .chain(platform)
                        .map(|hit| hit.time_of_impact.clamp(0.0, 1.0))
                        .fold(1.0, f32::min)
                }

                /// Fills `nearby` with the planes next to the character
                /// once it `moved`.
                fn look_around(&self, moved: Vector, nearby: &mut Nearby) {
                    nearby.planes.clear();
                    let pose = self.pose_after(moved);
                    let around = self.shape.compute_aabb(&pose).loosened(REACH);
                    for (_, other) in self.others.intersect_aabb_conservative(around) {
                        self.add_planes(moved, other, other.position(), nearby);
                    }
                    if let Some((platform, at)) = &self.platform {
                        self.add_planes(moved, platform, at, nearby);
                    }
                }

                /// Adds the sides of `other`, which is `at` a place, next
                /// to the character once it `moved`.
                fn add_planes(
                    &self,
                    moved: Vector,
                    other: &Collider,
                    at: &Pose,
                    nearby: &mut Nearby,
                ) {
                    let Nearby { planes, manifolds } = nearby;
                    // Nearer, rapier would push it with the strength of
                    // something that nothing stops.
                    let gap = if self.is_dynamic(other.parent()) {
                        CONTACT_SKIN
                    } else {
                        GAP
                    };
                    let pose = self.pose_after(moved);
                    manifolds.clear();
                    // Shapes rapier cannot compare touch nothing.
                    let _ = DefaultQueryDispatcher.contact_manifolds(
                        &pose.inv_mul(at),
                        self.shape,
                        other.shape(),
                        REACH,
                        manifolds,
                        &mut None,
                    );
                    for manifold in &*manifolds {
                        let mut distance = f32::INFINITY;
                        let mut points = 0.0;
                        let mut sum = Vector::ZERO;
                        for point in manifold.points.iter().filter(|point| point.dist <= REACH) {
                            distance = distance.min(point.dist);
                            points += 1.0;
                            sum += *at * point.local_p2;
                        }
                        if points > 0.0 {
                            let normal = -(pose.rotation * manifold.local_n1);
                            let surface = Surface::facing(normal.dot(self.up), self.floor_cosine);
                            planes.push(Plane {
                                normal,
                                surface,
                                body: other.parent(),
                                point: sum / points,
                                way_out: way_out(surface, normal, self.up),
                                room: distance - gap - normal.dot(moved),
                                push: 0.0,
                            });
                        }
                    }
                }

                /// How far to go up from `moved` to stand on a step that
                /// is on the way to `wanted`, if there is one.
                fn rise_of_step(
                    &self,
                    moved: Vector,
                    wanted: Vector,
                    planes: &[Plane],
                ) -> Option<f32> {
                    let way = wanted - moved;
                    planes
                        .iter()
                        .filter(|plane| {
                            plane.surface == Surface::Wall
                                && plane.touches(moved)
                                && way.dot(plane.normal) < -TINY
                        })
                        .find_map(|plane| {
                            let rise = self.top_beside(moved, plane)?;
                            let above = moved + self.up * rise;
                            let onto = -self.level(plane.normal) * (GAP + STEP_PROBE);
                            let is_free = self.free_part(moved, self.up * rise) >= 1.0
                                && self.free_part(above, onto) >= 1.0;
                            is_free.then_some(rise)
                        })
                }

                /// How far over the character's feet is where it would
                /// stand on what `plane` is the edge of, if it is as low as
                /// a step, with a floor on top. Bodies that can be pushed
                /// are not steps.
                fn top_beside(&self, moved: Vector, plane: &Plane) -> Option<f32> {
                    if self.step_height <= 0.0 || self.is_dynamic(plane.body) {
                        return None;
                    }
                    let highest = self.feet(moved) + self.step_height;
                    let inside = plane.point - self.level(plane.normal) * STEP_PROBE;
                    let from = inside + self.up * (highest - inside.dot(self.up));
                    let (depth, top) = self.floor_under(from, self.step_height)?;
                    // Inside something from the start: it goes on upward.
                    let rise = self.step_height - depth + GAP;
                    // The same side all along is a slope, not an edge.
                    let is_edge = top.dot(plane.normal) < SAME_SIDE;
                    (is_edge && depth > 0.0 && rise > TINY).then_some(rise)
                }

                /// How high the lowest point of the character is once it
                /// `moved`, along "up".
                fn feet(&self, moved: Vector) -> f32 {
                    let bounds = self.shape.compute_aabb(&self.pose_after(moved));
                    bounds.center().dot(self.up) - bounds.half_extents().dot(self.up.abs())
                }

                /// How far under `from` is a floor, at most `depth`, and
                /// its normal; 0 if `from` is inside something.
                fn floor_under(&self, from: Vector, depth: f32) -> Option<(f32, Vector)> {
                    let ray = Ray::new(from, -self.up);
                    let mut others = self.others;
                    others.filter.flags |= QueryFilterFlags::EXCLUDE_DYNAMIC;
                    let other = others
                        .cast_ray_and_get_normal(&ray, depth, true)
                        .map(|(_, hit)| hit);
                    let platform = self.platform.and_then(|(collider, at)| {
                        collider
                            .shape()
                            .cast_ray_and_get_normal(&at, &ray, depth, true)
                    });
                    other
                        .into_iter()
                        .chain(platform)
                        .min_by(|a, b| a.time_of_impact.total_cmp(&b.time_of_impact))
                        .filter(|hit| {
                            hit.time_of_impact <= 0.0
                                || hit.normal.dot(self.up) >= self.floor_cosine
                        })
                        .map(|hit| (hit.time_of_impact, hit.normal))
                }

                /// Where a character that `moved` stands once taken down to
                /// the floor at most `drop` under it, and the body of that
                /// floor. On the edge of a step it does not go down: it
                /// stays level with the top, as if its feet were flat.
                fn go_down(
                    &self,
                    moved: Vector,
                    drop: f32,
                    nearby: &mut Nearby,
                ) -> Option<(Vector, Option<RigidBodyHandle>)> {
                    if let Some(floor) = floor_touched(moved, &nearby.planes) {
                        return Some((moved, floor));
                    }
                    let way = -self.up * drop;
                    let part = self.free_part(moved, way);
                    if part < 1.0 {
                        let landed = moved + way * part;
                        self.look_around(landed, nearby);
                        let edge = nearby.planes.iter().find_map(|plane| {
                            let rise = self.top_beside(landed, plane)?;
                            let sunk = moved.dot(self.up).max(0.0) - landed.dot(self.up);
                            Some((landed + self.up * rise.min(sunk), plane.body))
                        });
                        if let Some((stood, body)) = edge {
                            self.look_around(stood, nearby);
                            return Some((stood, body));
                        }
                        if let Some(floor) = floor_touched(landed, &nearby.planes) {
                            let stood = closest_allowed(landed, &mut nearby.planes);
                            return Some((stood, floor));
                        }
                        self.look_around(moved, nearby);
                    }
                    None
                }

                /// The part of `normal` that goes sideways, one unit long.
                fn level(&self, normal: Vector) -> Vector {
                    (normal - self.up * normal.dot(self.up)).normalize_or_zero()
                }

                fn is_dynamic(&self, body: Option<RigidBodyHandle>) -> bool {
                    body.and_then(|body| self.others.bodies.get(body))
                        .is_some_and(|body| body.is_dynamic())
                }
            }

            /// The body of the floor a character that `moved` touches.
            fn floor_touched(moved: Vector, planes: &[Plane]) -> Option<Option<RigidBodyHandle>> {
                planes
                    .iter()
                    .find(|plane| plane.surface == Surface::Floor && plane.touches(moved))
                    .map(|plane| plane.body)
            }

            /// Where a `surface` that pushes along `normal` sends who goes
            /// into it, by one unit along the normal.
            ///
            /// Floors send straight up, so standing on a slope does not
            /// slide and walking on it does not slow down; walls send
            /// sideways, so walking into a steep slope does not climb it
            /// and falling on it slides down.
            pub(in crate::character) fn way_out(
                surface: Surface,
                normal: Vector,
                up: Vector,
            ) -> Vector {
                let upness = normal.dot(up);
                match surface {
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
        }
    };
}

walkers_of!(walker_2d, rapier2d);
walkers_of!(walker_3d, rapier3d);
