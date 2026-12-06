//! `to_string()` of objects (decision 92): the version of their class, or
//! by default their class and public fields (nodes by their name), written
//! as `star_script_runtime::describe` writes them for the compiled game.

use star_script_runtime::describe;

use super::Machine;
use crate::error::RunError;
use crate::value::{Value, read};

impl Machine {
    /// `object.to_string()`: the version its class runs, or the default.
    pub(super) fn object_text(&self, object: &Value) -> Result<String, RunError> {
        match self.class_of(object)?.to_text {
            Some(function) => match self.call(function, vec![object.clone()])? {
                Value::String(text) => Ok(text.to_string()),
                _ => Err(RunError::Internal("`to_string` that gives no `string`")),
            },
            None => self.default_text(object),
        }
    }

    /// How `object` is written unless a class writes its `to_string()`.
    pub(super) fn default_text(&self, object: &Value) -> Result<String, RunError> {
        let class = self.class_of(object)?;
        Ok(match object {
            Value::Node(node) => describe::node(&class.name, &node.engine.node.name.get()),
            Value::Color(color) => color.engine.to_text(),
            Value::Vec2(vector) => vector.engine.to_text(),
            Value::Vec3(vector) => vector.engine.to_text(),
            Value::Body(body) => body.engine.to_text(),
            Value::Sound(sound) => sound.engine.to_text(),
            Value::TweenOptions(options) => options.engine.to_text(),
            _ => self.fields_text(object)?,
        })
    }

    /// `Class(name: value, …)` with the public fields of the program's
    /// classes of `object`, those of its bases first.
    fn fields_text(&self, object: &Value) -> Result<String, RunError> {
        let class = self.class_of(object)?;
        let values = object
            .object()
            .ok_or(RunError::Internal("fields of a value that is no object"))?
            .fields()?;
        let mut layouts = Vec::new();
        for ancestor in class.ancestors.iter().rev() {
            let ancestor = self
                .code
                .classes
                .get(ancestor.0)
                .ok_or(RunError::Internal("unknown class"))?;
            layouts.extend(&ancestor.fields);
        }
        let mut fields = Vec::new();
        for (layout, value) in layouts.iter().zip(&values) {
            if layout.public {
                fields.push((layout.name.as_str(), self.text_inside(value)?));
            }
        }
        Ok(describe::object(&class.name, &fields))
    }

    /// `value` as it is written inside an object's `to_string()`: texts in
    /// quotes, `null`, lists in brackets, objects as their `to_string()`.
    fn text_inside(&self, value: &Value) -> Result<String, RunError> {
        Ok(match value {
            Value::Null => describe::NULL.to_owned(),
            Value::String(text) => describe::quoted(text),
            Value::List(elements) => {
                // A copy: `to_string()` may run StarScript, which may use
                // the list.
                let elements = read(elements)?.clone();
                let texts = elements
                    .iter()
                    .map(|element| self.text_inside(element))
                    .collect::<Result<Vec<_>, _>>()?;
                describe::list(&texts)
            }
            value if value.object().is_some() => self.object_text(value)?,
            value => value.to_text()?.to_string(),
        })
    }
}
