//! How `to_string()` writes objects unless their class writes its own
//! (decision 92): `Enemy(health: 3, name: "Ana")`, and nodes by their
//! name, `Sprite("hero")`.

use std::rc::Rc;

use crate::List;
use crate::float_to_string;
use crate::objects::ObjectMethods;

/// A value as it is written inside an object's `to_string()`: numbers and
/// `bool` as their own `to_string()`, texts in quotes, `null`, lists in
/// brackets, and objects as their `to_string()`.
pub trait Describe {
    /// The value, written.
    fn describe(&self) -> String;
}

macro_rules! plain_description {
    ($($ty:ty),*) => {
        $(
            impl Describe for $ty {
                fn describe(&self) -> String {
                    self.to_string()
                }
            }
        )*
    };
}

plain_description!(i16, i32, i64, bool);

impl Describe for f32 {
    fn describe(&self) -> String {
        float_to_string(self)
    }
}

impl Describe for f64 {
    fn describe(&self) -> String {
        float_to_string(self)
    }
}

impl Describe for String {
    fn describe(&self) -> String {
        quoted(self)
    }
}

impl<T: Describe> Describe for Option<T> {
    fn describe(&self) -> String {
        self.as_ref()
            .map_or_else(|| NULL.to_owned(), Describe::describe)
    }
}

impl<T: Describe + Clone> Describe for List<T> {
    fn describe(&self) -> String {
        let elements: Vec<String> = self.snapshot().iter().map(Describe::describe).collect();
        list(&elements)
    }
}

/// Objects: their `to_string()`, which their class may write.
impl<T: ?Sized + ObjectMethods> Describe for Rc<T> {
    fn describe(&self) -> String {
        T::to_string_(self)
    }
}

/// How `null` is written.
pub const NULL: &str = "null";

/// `"text"`: a text inside an object's description.
#[must_use]
pub fn quoted(text: &str) -> String {
    format!("\"{text}\"")
}

/// `[a, b]`: a list whose elements are written already.
#[must_use]
pub fn list(elements: &[String]) -> String {
    format!("[{}]", elements.join(", "))
}

/// `Class(name: value, …)`: an object of `class` with its public fields,
/// each with its value written already.
#[must_use]
pub fn object(class: &str, fields: &[(&str, String)]) -> String {
    let fields: Vec<String> = fields
        .iter()
        .map(|(name, value)| format!("{name}: {value}"))
        .collect();
    format!("{class}({})", fields.join(", "))
}

/// `Class("name")`: a node of `class`, by its name.
#[must_use]
pub fn node(class: &str, name: &str) -> String {
    format!("{class}({})", quoted(name))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_are_written_as_inside_objects() {
        assert_eq!(3_i32.describe(), "3");
        assert_eq!(2.0_f32.describe(), "2.0");
        assert_eq!("Ana".to_owned().describe(), "\"Ana\"");
        assert_eq!(None::<i32>.describe(), "null");
        assert_eq!(List::from_vec(vec![1_i32, 2]).describe(), "[1, 2]");
    }

    #[test]
    fn objects_show_their_class_and_fields() {
        let fields = [
            ("health", 3_i32.describe()),
            ("name", "Ana".to_owned().describe()),
        ];

        assert_eq!(object("Enemy", &fields), "Enemy(health: 3, name: \"Ana\")");
        assert_eq!(object("Empty", &[]), "Empty()");
        assert_eq!(node("Sprite", "hero"), "Sprite(\"hero\")");
    }
}
