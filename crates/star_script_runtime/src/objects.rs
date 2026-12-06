//! What every StarScript object has (decision 92): `equals`, which `==`
//! runs, and `to_string()`, which writes it inside other values.

use std::rc::Rc;

/// The methods every class has, for objects seen as a class (`dyn Object`
/// of its module): the generated Rust implements it for each class, each
/// method running the version of the object's class.
pub trait ObjectMethods {
    /// `this == other`: `this.equals(other)`.
    fn equals_(this: &Rc<Self>, other: &Rc<Self>) -> bool;

    /// `this.to_string()`.
    fn to_string_(this: &Rc<Self>) -> String;
}

/// Whether `this` and `other` are the same object, whatever class the
/// references are seen as: what `equals` gives unless a class says
/// otherwise.
#[must_use]
pub fn same_object<T: ?Sized>(this: &Rc<T>, other: &Rc<T>) -> bool {
    std::ptr::addr_eq(Rc::as_ptr(this), Rc::as_ptr(other))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_object_is_identity() {
        let first = Rc::new(1);
        let same = Rc::clone(&first);

        assert!(same_object(&first, &same));
        assert!(!same_object(&first, &Rc::new(1)));
    }
}
