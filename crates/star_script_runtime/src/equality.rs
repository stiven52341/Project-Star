//! `==` and `!=` as StarScript defines them.

use std::rc::Rc;

use crate::objects::ObjectMethods;

/// Equality in StarScript: values by content, objects by their `equals`.
///
/// - `int`, `float`, `bool` and `string` compare their values.
/// - Lists compare their elements, in order.
/// - Objects run their class's `equals` (decision 92): by default it is
///   true only for the same object.
/// - `null` is only equal to `null`.
pub trait StarEq {
    /// Whether `self == other` in StarScript.
    fn star_eq(&self, other: &Self) -> bool;
}

macro_rules! value_equality {
    ($($ty:ty),*) => {
        $(
            impl StarEq for $ty {
                #[allow(clippy::float_cmp)] // StarScript's `==` is exact, like Rust's.
                fn star_eq(&self, other: &Self) -> bool {
                    self == other
                }
            }
        )*
    };
}

value_equality!(i16, i32, i64, f32, f64, bool, String);

impl<T: StarEq> StarEq for Option<T> {
    fn star_eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Some(left), Some(right)) => left.star_eq(right),
            (None, None) => true,
            _ => false,
        }
    }
}

/// Objects: their `equals`.
impl<T: ?Sized + ObjectMethods> StarEq for Rc<T> {
    fn star_eq(&self, other: &Self) -> bool {
        T::equals_(self, other)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_compare_by_content() {
        assert!(3_i64.star_eq(&3));
        assert!("a".to_owned().star_eq(&"a".to_owned()));
        assert!(!1.5_f32.star_eq(&2.5));
    }

    /// An object whose `equals` compares the number it holds.
    struct Counter(i32);

    impl ObjectMethods for Counter {
        fn equals_(this: &Rc<Self>, other: &Rc<Self>) -> bool {
            this.0 == other.0
        }

        fn to_string_(this: &Rc<Self>) -> String {
            this.0.to_string()
        }
    }

    #[test]
    fn objects_compare_with_their_equals() {
        let first = Rc::new(Counter(1));

        assert!(first.star_eq(&Rc::new(Counter(1))));
        assert!(!first.star_eq(&Rc::new(Counter(2))));
    }

    #[test]
    fn null_is_only_equal_to_null() {
        assert!(None::<i64>.star_eq(&None));
        assert!(!Some(1_i64).star_eq(&None));
        assert!(Some(1_i64).star_eq(&Some(1)));
    }
}
