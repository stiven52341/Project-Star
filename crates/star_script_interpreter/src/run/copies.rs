//! `copy()` of objects (decision 92): by default a new object of the same
//! class with the same values in its fields (objects and lists in them are
//! shared), as the generated Rust copies them.

use std::rc::Rc;

use star_script_runtime::nodes;
use star_script_runtime::try_copy_of_class;

use super::Machine;
use crate::error::RunError;
use crate::host::{Interpreted, NodeObject};
use crate::tree::{ClassRef, EngineCall, EngineMethod};
use crate::value::{Object, Value};

impl Machine {
    /// The `copy()` an object gets unless its class writes its own.
    pub(super) fn default_copy(&self, object: &Value) -> Result<Value, RunError> {
        Ok(match object {
            Value::Node(node) => self.node_copy(node)?,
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

    /// A copy of `node` out of any tree, with a copy of each child (made by
    /// the child's own `copy()`).
    fn node_copy(&self, node: &Rc<NodeObject>) -> Result<Value, RunError> {
        let copy = Rc::new(copied(node, node.engine.copy())?);
        let children: Vec<Rc<NodeObject>> = node.engine.node.children().clone();
        for child in children {
            let call = EngineCall::Object { null_safe: false };
            match self.engine(EngineMethod::Copy, call, vec![Value::Node(child)])? {
                Value::Node(child) => nodes::add_child::<Interpreted>(&copy, child),
                _ => return Err(RunError::Internal("`copy` of a node that gives no node")),
            }
        }
        Ok(Value::Node(copy))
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
