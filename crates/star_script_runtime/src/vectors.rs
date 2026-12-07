//! StarScript's `Vec2` and `Vec3`: objects with `float` components, shared
//! like every object (decision 91); `copy()` makes an independent one.

use crate::Field;
use crate::operations::float_to_string;

/// The fields of a `Vec2`.
pub struct Vec2Fields {
    /// `x`: across.
    pub x: Field<f32>,
    /// `y`: up or down.
    pub y: Field<f32>,
}

impl Vec2Fields {
    /// A vector with the components `x` and `y`.
    #[must_use]
    pub const fn new(x: f32, y: f32) -> Self {
        Self {
            x: Field::new(x),
            y: Field::new(y),
        }
    }

    /// Its components now, in the order `[x, y]`.
    #[must_use]
    pub fn components(&self) -> [f32; 2] {
        [self.x.get(), self.y.get()]
    }

    /// `copy()`: a new vector with the same components now.
    #[must_use]
    pub fn copy(&self) -> Self {
        let [x, y] = self.components();
        Self::new(x, y)
    }

    /// `to_string()`: `(x, y)`, each as a `float` shows itself.
    #[must_use]
    pub fn to_text(&self) -> String {
        components_text(&self.components())
    }

    /// `self + other`: a new vector.
    #[must_use]
    pub fn plus(&self, other: &Self) -> Self {
        Self::of_components(combine(self.components(), other.components(), |a, b| a + b))
    }

    /// `self - other`: a new vector.
    #[must_use]
    pub fn minus(&self, other: &Self) -> Self {
        Self::of_components(combine(self.components(), other.components(), |a, b| a - b))
    }

    /// `self * factor` (and `factor * self`): a new vector.
    #[must_use]
    pub fn times(&self, factor: f32) -> Self {
        Self::of_components(self.components().map(|component| component * factor))
    }

    /// `self / divisor`: a new vector. As with `float`, dividing by zero
    /// gives infinities, not an error.
    #[must_use]
    pub fn divided(&self, divisor: f32) -> Self {
        Self::of_components(self.components().map(|component| component / divisor))
    }

    /// `-self`: a new vector.
    #[must_use]
    pub fn negated(&self) -> Self {
        Self::of_components(self.components().map(|component| -component))
    }

    /// `length()`: how long the vector is.
    #[must_use]
    pub fn length(&self) -> f32 {
        self.length_squared().sqrt()
    }

    /// `length_squared()`: the length times itself, cheaper than
    /// `length()` to compare distances.
    #[must_use]
    pub fn length_squared(&self) -> f32 {
        dot(self.components(), self.components())
    }

    /// `normalized()`: a new vector of length 1 the same way; a vector of
    /// length 0 gives one of length 0, not an error.
    #[must_use]
    pub fn normalized(&self) -> Self {
        Self::of_components(normalized(self.components()))
    }

    /// `dot(other)`: the sum of the products of the components.
    #[must_use]
    pub fn dot(&self, other: &Self) -> f32 {
        dot(self.components(), other.components())
    }

    /// `distance_to(other)`: how far `other` is from this point.
    #[must_use]
    pub fn distance_to(&self, other: &Self) -> f32 {
        other.minus(self).length()
    }

    /// `lerp(to, weight)`: a new vector `weight` of the way to `to` (0 is
    /// this one, 1 is `to`; other weights go beyond them).
    #[must_use]
    pub fn lerp(&self, to: &Self, weight: f32) -> Self {
        Self::of_components(lerp(self.components(), to.components(), weight))
    }

    /// `angle()`: the angle from the positive x axis to the vector, in
    /// radians counterclockwise, from -π to π (as a node's `rotation`).
    #[must_use]
    pub fn angle(&self) -> f32 {
        self.y.get().atan2(self.x.get())
    }

    /// `rotated(angle)`: a new vector turned `angle` radians
    /// counterclockwise.
    #[must_use]
    pub fn rotated(&self, angle: f32) -> Self {
        let [x, y] = self.components();
        let (sine, cosine) = angle.sin_cos();
        Self::new(x * cosine - y * sine, x * sine + y * cosine)
    }

    fn of_components([x, y]: [f32; 2]) -> Self {
        Self::new(x, y)
    }
}

/// The fields of a `Vec3`.
pub struct Vec3Fields {
    /// `x`: across.
    pub x: Field<f32>,
    /// `y`: up or down.
    pub y: Field<f32>,
    /// `z`: forward or back.
    pub z: Field<f32>,
}

impl Vec3Fields {
    /// A vector with the components `x`, `y` and `z`.
    #[must_use]
    pub const fn new(x: f32, y: f32, z: f32) -> Self {
        Self {
            x: Field::new(x),
            y: Field::new(y),
            z: Field::new(z),
        }
    }

    /// Its components now, in the order `[x, y, z]`.
    #[must_use]
    pub fn components(&self) -> [f32; 3] {
        [self.x.get(), self.y.get(), self.z.get()]
    }

    /// `copy()`: a new vector with the same components now.
    #[must_use]
    pub fn copy(&self) -> Self {
        let [x, y, z] = self.components();
        Self::new(x, y, z)
    }

    /// `to_string()`: `(x, y, z)`, each as a `float` shows itself.
    #[must_use]
    pub fn to_text(&self) -> String {
        components_text(&self.components())
    }

    /// `self + other`: a new vector.
    #[must_use]
    pub fn plus(&self, other: &Self) -> Self {
        Self::of_components(combine(self.components(), other.components(), |a, b| a + b))
    }

    /// `self - other`: a new vector.
    #[must_use]
    pub fn minus(&self, other: &Self) -> Self {
        Self::of_components(combine(self.components(), other.components(), |a, b| a - b))
    }

    /// `self * factor` (and `factor * self`): a new vector.
    #[must_use]
    pub fn times(&self, factor: f32) -> Self {
        Self::of_components(self.components().map(|component| component * factor))
    }

    /// `self / divisor`: a new vector. As with `float`, dividing by zero
    /// gives infinities, not an error.
    #[must_use]
    pub fn divided(&self, divisor: f32) -> Self {
        Self::of_components(self.components().map(|component| component / divisor))
    }

    /// `-self`: a new vector.
    #[must_use]
    pub fn negated(&self) -> Self {
        Self::of_components(self.components().map(|component| -component))
    }

    /// `length()`: how long the vector is.
    #[must_use]
    pub fn length(&self) -> f32 {
        self.length_squared().sqrt()
    }

    /// `length_squared()`: the length times itself, cheaper than
    /// `length()` to compare distances.
    #[must_use]
    pub fn length_squared(&self) -> f32 {
        dot(self.components(), self.components())
    }

    /// `normalized()`: a new vector of length 1 the same way; a vector of
    /// length 0 gives one of length 0, not an error.
    #[must_use]
    pub fn normalized(&self) -> Self {
        Self::of_components(normalized(self.components()))
    }

    /// `dot(other)`: the sum of the products of the components.
    #[must_use]
    pub fn dot(&self, other: &Self) -> f32 {
        dot(self.components(), other.components())
    }

    /// `distance_to(other)`: how far `other` is from this point.
    #[must_use]
    pub fn distance_to(&self, other: &Self) -> f32 {
        other.minus(self).length()
    }

    /// `lerp(to, weight)`: a new vector `weight` of the way to `to` (0 is
    /// this one, 1 is `to`; other weights go beyond them).
    #[must_use]
    pub fn lerp(&self, to: &Self, weight: f32) -> Self {
        Self::of_components(lerp(self.components(), to.components(), weight))
    }

    /// `cross(other)`: a new vector perpendicular to both, as long as the
    /// area of the parallelogram they make (right-handed).
    #[must_use]
    pub fn cross(&self, other: &Self) -> Self {
        let [ax, ay, az] = self.components();
        let [bx, by, bz] = other.components();
        Self::new(ay * bz - az * by, az * bx - ax * bz, ax * by - ay * bx)
    }

    fn of_components([x, y, z]: [f32; 3]) -> Self {
        Self::new(x, y, z)
    }
}

/// The components of two vectors joined one by one with `operation`.
fn combine<const N: usize>(
    left: [f32; N],
    right: [f32; N],
    operation: impl Fn(f32, f32) -> f32,
) -> [f32; N] {
    let mut joined = left;
    for (component, other) in joined.iter_mut().zip(right) {
        *component = operation(*component, other);
    }
    joined
}

/// The sum of the products of the components of two vectors.
fn dot<const N: usize>(left: [f32; N], right: [f32; N]) -> f32 {
    left.iter().zip(right).map(|(a, b)| a * b).sum()
}

/// `components` scaled to length 1, or as they are if their length is 0.
fn normalized<const N: usize>(components: [f32; N]) -> [f32; N] {
    let length = dot(components, components).sqrt();
    if length == 0.0 {
        return components;
    }
    components.map(|component| component / length)
}

/// The components `weight` of the way from `from` to `to`.
fn lerp<const N: usize>(from: [f32; N], to: [f32; N], weight: f32) -> [f32; N] {
    combine(from, to, |start, end| start + (end - start) * weight)
}

/// `(a, b, …)`, each component as `float.to_string()` writes it.
fn components_text(components: &[f32]) -> String {
    let texts: Vec<String> = components.iter().map(float_to_string).collect();
    format!("({})", texts.join(", "))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copies_do_not_share_their_components() {
        let vector = Vec2Fields::new(1.0, 2.0);
        let copy = vector.copy();
        vector.x.set(5.0);

        assert_eq!(vector.components(), [5.0, 2.0]);
        assert_eq!(copy.components(), [1.0, 2.0]);
        assert_eq!(
            Vec3Fields::new(1.0, 2.0, 3.0).copy().components(),
            [1.0, 2.0, 3.0]
        );
    }

    #[test]
    fn operations_give_new_vectors() {
        let a = Vec2Fields::new(1.0, 2.0);
        let b = Vec2Fields::new(0.5, -1.0);

        assert_eq!(a.plus(&b).components(), [1.5, 1.0]);
        assert_eq!(a.minus(&b).components(), [0.5, 3.0]);
        assert_eq!(a.times(2.0).components(), [2.0, 4.0]);
        assert_eq!(a.divided(2.0).components(), [0.5, 1.0]);
        assert_eq!(a.negated().components(), [-1.0, -2.0]);
        assert_eq!(a.components(), [1.0, 2.0]);
        let c = Vec3Fields::new(1.0, 2.0, 3.0);
        assert_eq!(
            c.plus(&c).times(0.5).negated().components(),
            [-1.0, -2.0, -3.0]
        );
    }

    #[test]
    fn vectors_read_as_their_components() {
        assert_eq!(Vec2Fields::new(1.0, -2.5).to_text(), "(1.0, -2.5)");
        assert_eq!(Vec3Fields::new(0.0, 1.0, 0.1).to_text(), "(0.0, 1.0, 0.1)");
    }

    #[test]
    fn lengths_and_distances() {
        let vector = Vec2Fields::new(3.0, 4.0);

        assert_eq!(vector.length(), 5.0);
        assert_eq!(vector.length_squared(), 25.0);
        assert_eq!(vector.distance_to(&Vec2Fields::new(0.0, 0.0)), 5.0);
        assert_eq!(Vec3Fields::new(2.0, 3.0, 6.0).length(), 7.0);
        assert_eq!(vector.dot(&Vec2Fields::new(2.0, -1.0)), 2.0);
    }

    #[test]
    fn normalizing_keeps_the_way_and_zero_stays_zero() {
        assert_eq!(
            Vec2Fields::new(3.0, 4.0).normalized().components(),
            [0.6, 0.8]
        );
        assert_eq!(
            Vec3Fields::new(0.0, 0.0, 0.0).normalized().components(),
            [0.0; 3]
        );
    }

    #[test]
    fn lerp_goes_part_of_the_way() {
        let from = Vec2Fields::new(0.0, 10.0);
        let to = Vec2Fields::new(4.0, 0.0);

        assert_eq!(from.lerp(&to, 0.25).components(), [1.0, 7.5]);
        assert_eq!(from.lerp(&to, 2.0).components(), [8.0, -10.0]);
    }

    #[test]
    fn angles_turn_counterclockwise() {
        let right = Vec2Fields::new(1.0, 0.0);

        assert_eq!(
            Vec2Fields::new(0.0, 2.0).angle(),
            std::f32::consts::FRAC_PI_2
        );
        assert_eq!(right.rotated(0.0).components(), [1.0, 0.0]);
        let turned = right.rotated(std::f32::consts::PI);
        assert!((turned.x.get() + 1.0).abs() < 1e-6 && turned.y.get().abs() < 1e-6);
    }

    #[test]
    fn cross_follows_the_right_hand() {
        let x = Vec3Fields::new(1.0, 0.0, 0.0);
        let y = Vec3Fields::new(0.0, 1.0, 0.0);

        assert_eq!(x.cross(&y).components(), [0.0, 0.0, 1.0]);
        assert_eq!(y.cross(&x).components(), [0.0, 0.0, -1.0]);
    }
}
