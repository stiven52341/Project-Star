//! The values fields start with when they are written as plain values:
//! what the editor's inspector shows for an `export` field until a scene
//! gives it another.

use crate::ast::{Expr, ExprKind, Literal, UnaryOperator};

use super::natives::{COLOR_CLASS, VEC2_CLASS, VEC3_CLASS, vector_constant};

/// A field's first value, written as a plain value in its class.
#[derive(Debug, Clone, PartialEq)]
pub enum FieldDefault {
    /// `true` or `false`.
    Bool(bool),
    /// A whole number.
    Int(i64),
    /// A number with decimals.
    Float(f64),
    /// A text.
    Text(String),
    /// `Color(r, g, b, a)` with numbers.
    Color([f64; 4]),
    /// `Vec2(x, y)` with numbers, or a constant of `Vec2`.
    Vec2([f64; 2]),
    /// `Vec3(x, y, z)` with numbers, or a constant of `Vec3`.
    Vec3([f64; 3]),
}

/// The value of `initializer` if it is a plain value: a literal, a negated
/// number, a `Color` or a vector made of numbers, or a constant of a
/// vector (`Vec2.UP`). `None` for anything computed.
pub(super) fn plain_value(initializer: &Expr) -> Option<FieldDefault> {
    match &initializer.kind {
        ExprKind::Literal(Literal::Bool(truth)) => Some(FieldDefault::Bool(*truth)),
        ExprKind::Literal(Literal::Integer(number)) => Some(FieldDefault::Int(*number)),
        ExprKind::Literal(Literal::Float(number)) => Some(FieldDefault::Float(*number)),
        ExprKind::Literal(Literal::String(text)) => Some(FieldDefault::Text(text.clone())),
        ExprKind::Unary {
            operator: UnaryOperator::Negate,
            operand,
        } => match plain_value(operand)? {
            FieldDefault::Int(number) => number.checked_neg().map(FieldDefault::Int),
            FieldDefault::Float(number) => Some(FieldDefault::Float(-number)),
            _ => None,
        },
        ExprKind::Call { callee, arguments } => construction(callee, arguments),
        ExprKind::Member { object, name, .. } => constant(object, &name.text),
        _ => None,
    }
}

/// `Color(r, g, b, a)`, `Vec2(x, y)` or `Vec3(x, y, z)`, if every part is
/// a number.
fn construction(callee: &Expr, arguments: &[Expr]) -> Option<FieldDefault> {
    let ExprKind::Name(class) = &callee.kind else {
        return None;
    };
    let parts = numbers(arguments)?;
    match class.as_str() {
        COLOR_CLASS => Some(FieldDefault::Color(parts.try_into().ok()?)),
        VEC2_CLASS => Some(FieldDefault::Vec2(parts.try_into().ok()?)),
        VEC3_CLASS => Some(FieldDefault::Vec3(parts.try_into().ok()?)),
        _ => None,
    }
}

/// A constant of a vector class, such as `Vec2.UP`.
fn constant(object: &Expr, name: &str) -> Option<FieldDefault> {
    let ExprKind::Name(class) = &object.kind else {
        return None;
    };
    let parts: Vec<f64> = vector_constant(class, name)?
        .iter()
        .map(|&part| f64::from(part))
        .collect();
    match class.as_str() {
        VEC2_CLASS => Some(FieldDefault::Vec2(parts.try_into().ok()?)),
        VEC3_CLASS => Some(FieldDefault::Vec3(parts.try_into().ok()?)),
        _ => None,
    }
}

/// The values of `arguments`, if every one is a number.
fn numbers(arguments: &[Expr]) -> Option<Vec<f64>> {
    arguments
        .iter()
        .map(|argument| match plain_value(argument)? {
            FieldDefault::Float(number) => Some(number),
            #[allow(clippy::cast_precision_loss)] // The parts of a color or vector are small.
            FieldDefault::Int(number) => Some(number as f64),
            _ => None,
        })
        .collect()
}
