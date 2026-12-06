//! `copy()` of objects (decision 92): by default a new object of the same
//! class with the same values in its fields (objects and lists in them are
//! shared), as the generated Rust copies them.

use std::rc::Rc;

use star_script_runtime::try_copy_of_class;

use super::Machine;
use crate::error::RunError;
use crate::tree::ClassRef;
use crate::value::{Object, Value};

impl Machine {
    /// The `copy()` an object gets unless its class writes its own.
    pub(super) fn default_copy(object: &Value) -> Result<Value, RunError> {
        Ok(match object {
            Value::Object(object) => Value::Object(Rc::new(copied(object, ())?)),
            Value::Color(color) => Value::Color(Rc::new(copied(color, color.engine.copy())?)),
            Value::Vec2(vector) => Value::Vec2(Rc::new(copied(vector, vector.engine.copy())?)),
            Value::Vec3(vector) => Value::Vec3(Rc::new(copied(vector, vector.engine.copy())?)),
            Value::Body(body) => Value::Body(Rc::new(copied(body, body.engine.copy())?)),
            Value::Sound(sound) => Value::Sound(Rc::new(copied(sound, sound.engine.copy())?)),
            Value::TweenOptions(options) => {
                Value::TweenOptions(Rc::new(copied(options, options.engine.copy())?))
            }
            _ => {
                return Err(RunError::Internal(
                    "`copy` of a value that cannot be copied",
                ));
            }
        })
    }

    /// `copy`, what a call of `copy()` gave, if it is of `class` (named
    /// `name`), as the call through a subclass promised (`null` passes:
    /// `?.` gave it).
    pub(super) fn copy_of_class(
        &self,
        copy: Value,
        class: ClassRef,
        name: &str,
    ) -> Result<Value, RunError> {
        let holds = matches!(copy, Value::Null) || self.is_instance(&copy, class);
        Ok(try_copy_of_class(holds.then_some(copy), name)?)
    }
}

/// A new object of the class of `object` with its script fields' values
/// and `engine` as its engine's fields.
fn copied<E>(object: &Object<E>, engine: E) -> Result<Object<E>, RunError> {
    Ok(Object::new(object.class(), object.fields()?, engine))
}
