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
}
