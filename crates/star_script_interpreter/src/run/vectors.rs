//! Arithmetic and methods of `Vec2` and `Vec3`, done by the runtime's
//! fields of vectors as in the generated Rust: each operation gives a new
//! vector.

use std::rc::Rc;

use star_script_runtime::vectors::{Vec2Fields, Vec3Fields};

use crate::error::RunError;
use crate::tree::{Arithmetic, EngineClass, VectorMethod};
use crate::value::{Object, Value};

/// Arguments that are not those of the vector method called: analysis
/// accepts no other.
const INVALID_ARGUMENTS: RunError = RunError::Internal("vector method with other arguments");

/// Operands that are not a vector and what it combines with: analysis
/// accepts no other.
const INVALID_OPERANDS: RunError = RunError::Internal("vector arithmetic with other operands");

/// A new `Vec2` value with `fields`.
pub(super) fn vec2(fields: Vec2Fields) -> Value {
    Value::Vec2(Rc::new(Object::new(
        EngineClass::Vec2.class(),
        Vec::new(),
        fields,
    )))
}

/// A new `Vec3` value with `fields`.
pub(super) fn vec3(fields: Vec3Fields) -> Value {
    Value::Vec3(Rc::new(Object::new(
        EngineClass::Vec3.class(),
        Vec::new(),
        fields,
    )))
}

/// `left operator right` when a side is a vector: `None` when neither is.
pub(super) fn arithmetic(
    operator: Arithmetic,
    left: &Value,
    right: &Value,
) -> Option<Result<Value, RunError>> {
    Some(match (left, right) {
        (Value::Vec2(left), Value::Vec2(right)) => between(
            operator,
            &left.engine,
            &right.engine,
            Vec2Fields::plus,
            Vec2Fields::minus,
        )
        .map(vec2),
        (Value::Vec3(left), Value::Vec3(right)) => between(
            operator,
            &left.engine,
            &right.engine,
            Vec3Fields::plus,
            Vec3Fields::minus,
        )
        .map(vec3),
        (Value::Vec2(vector), Value::Float(factor)) => scaled(
            operator,
            *factor,
            |factor| vector.engine.times(factor),
            |divisor| vector.engine.divided(divisor),
        )
        .map(vec2),
        (Value::Vec3(vector), Value::Float(factor)) => scaled(
            operator,
            *factor,
            |factor| vector.engine.times(factor),
            |divisor| vector.engine.divided(divisor),
        )
        .map(vec3),
        (Value::Float(factor), Value::Vec2(vector)) if operator == Arithmetic::Multiply => {
            Ok(vec2(vector.engine.times(*factor)))
        }
        (Value::Float(factor), Value::Vec3(vector)) if operator == Arithmetic::Multiply => {
            Ok(vec3(vector.engine.times(*factor)))
        }
        (Value::Vec2(_) | Value::Vec3(_), _) | (_, Value::Vec2(_) | Value::Vec3(_)) => {
            Err(INVALID_OPERANDS)
        }
        _ => return None,
    })
}

/// `-vector`: `None` when `value` is not a vector.
pub(super) fn negate(value: &Value) -> Option<Value> {
    match value {
        Value::Vec2(vector) => Some(vec2(vector.engine.negated())),
        Value::Vec3(vector) => Some(vec3(vector.engine.negated())),
        _ => None,
    }
}

/// `left + right` or `left - right` between vectors of one kind.
fn between<F>(
    operator: Arithmetic,
    left: &F,
    right: &F,
    plus: fn(&F, &F) -> F,
    minus: fn(&F, &F) -> F,
) -> Result<F, RunError> {
    match operator {
        Arithmetic::Add => Ok(plus(left, right)),
        Arithmetic::Subtract => Ok(minus(left, right)),
        _ => Err(INVALID_OPERANDS),
    }
}

/// `vector * factor` or `vector / factor`.
fn scaled<F>(
    operator: Arithmetic,
    factor: f32,
    times: impl FnOnce(f32) -> F,
    divided: impl FnOnce(f32) -> F,
) -> Result<F, RunError> {
    match operator {
        Arithmetic::Multiply => Ok(times(factor)),
        Arithmetic::Divide => Ok(divided(factor)),
        _ => Err(INVALID_OPERANDS),
    }
}

/// `vector.method(arguments)`.
pub(super) fn method(
    method: VectorMethod,
    vector: &Value,
    arguments: &[Value],
) -> Result<Value, RunError> {
    match vector {
        Value::Vec2(vector) => vec2_method(method, &vector.engine, arguments),
        Value::Vec3(vector) => vec3_method(method, &vector.engine, arguments),
        _ => Err(INVALID_ARGUMENTS),
    }
}

fn vec2_method(
    method: VectorMethod,
    vector: &Vec2Fields,
    arguments: &[Value],
) -> Result<Value, RunError> {
    Ok(match (method, arguments) {
        (VectorMethod::Length, []) => Value::Float(vector.length()),
        (VectorMethod::LengthSquared, []) => Value::Float(vector.length_squared()),
        (VectorMethod::Normalized, []) => vec2(vector.normalized()),
        (VectorMethod::Dot, [Value::Vec2(other)]) => Value::Float(vector.dot(&other.engine)),
        (VectorMethod::DistanceTo, [Value::Vec2(other)]) => {
            Value::Float(vector.distance_to(&other.engine))
        }
        (VectorMethod::Lerp, [Value::Vec2(to), Value::Float(weight)]) => {
            vec2(vector.lerp(&to.engine, *weight))
        }
        (VectorMethod::Angle, []) => Value::Float(vector.angle()),
        (VectorMethod::Rotated, [Value::Float(angle)]) => vec2(vector.rotated(*angle)),
        _ => return Err(INVALID_ARGUMENTS),
    })
}

fn vec3_method(
    method: VectorMethod,
    vector: &Vec3Fields,
    arguments: &[Value],
) -> Result<Value, RunError> {
    Ok(match (method, arguments) {
        (VectorMethod::Length, []) => Value::Float(vector.length()),
        (VectorMethod::LengthSquared, []) => Value::Float(vector.length_squared()),
        (VectorMethod::Normalized, []) => vec3(vector.normalized()),
        (VectorMethod::Dot, [Value::Vec3(other)]) => Value::Float(vector.dot(&other.engine)),
        (VectorMethod::DistanceTo, [Value::Vec3(other)]) => {
            Value::Float(vector.distance_to(&other.engine))
        }
        (VectorMethod::Lerp, [Value::Vec3(to), Value::Float(weight)]) => {
            vec3(vector.lerp(&to.engine, *weight))
        }
        (VectorMethod::Cross, [Value::Vec3(other)]) => vec3(vector.cross(&other.engine)),
        _ => return Err(INVALID_ARGUMENTS),
    })
}
