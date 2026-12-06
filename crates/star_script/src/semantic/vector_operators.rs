//! Arithmetic with `Vec2` and `Vec3` (decision 91): `+` and `-` between
//! vectors of one kind, `*` by a number on either side, `/` by a number, and
//! `-` before a vector. Each gives a new vector.

use super::checker::Checker;
use super::{SemanticErrorKind, Type};
use crate::Span;
use crate::ast::{BinaryOperator, Expr, ExprKind, Literal, UnaryOperator};

impl Checker<'_> {
    /// The type of `left operator right` when a side is a vector: `None`
    /// when neither is, so the operation is checked as between numbers.
    /// An invalid operation is reported and gives [`Type::Error`].
    pub(super) fn vector_arithmetic(
        &mut self,
        operator: BinaryOperator,
        (left, left_type): (&Expr, &Type),
        (right, right_type): (&Expr, &Type),
        span: Span,
    ) -> Option<Type> {
        let left_is_vector = self.analysis.classes.is_vector(left_type);
        let right_is_vector = self.analysis.classes.is_vector(right_type);
        if !left_is_vector && !right_is_vector {
            return None;
        }
        let result = match operator {
            BinaryOperator::Add | BinaryOperator::Subtract if left_type == right_type => {
                Some(left_type.clone())
            }
            BinaryOperator::Multiply | BinaryOperator::Divide
                if left_is_vector && self.scales(right, right_type) =>
            {
                Some(left_type.clone())
            }
            BinaryOperator::Multiply if right_is_vector && self.scales(left, left_type) => {
                Some(right_type.clone())
            }
            _ => None,
        };
        if result.is_none() && !left_type.is_error() && !right_type.is_error() {
            let kind = SemanticErrorKind::InvalidOperands {
                operator: operator.symbol(),
                left: self.type_name(left_type),
                right: self.type_name(right_type),
            };
            self.error(kind, span);
        }
        Some(result.unwrap_or(Type::Error))
    }

    /// `-vector`: the type of the negated vector, if `operand` is one.
    pub(super) fn negated_vector(&self, operator: UnaryOperator, operand: &Type) -> Option<Type> {
        (operator == UnaryOperator::Negate && self.analysis.classes.is_vector(operand))
            .then(|| operand.clone())
    }

    /// Whether `factor`, of type `ty`, can multiply or divide a vector: a
    /// number that is a `float` or becomes one by itself. A number literal
    /// is taken as a `float` (`v * 2`).
    fn scales(&mut self, factor: &Expr, ty: &Type) -> bool {
        if is_number_literal(factor) {
            self.expression(factor, Some(&Type::Float));
            return true;
        }
        ty.is_numeric() && self.analysis.classes.is_assignable(ty, &Type::Float)
    }
}

/// `2`, `2.5` or `-2`.
fn is_number_literal(expression: &Expr) -> bool {
    match &expression.kind {
        ExprKind::Literal(Literal::Integer(_) | Literal::Float(_)) => true,
        ExprKind::Unary {
            operator: UnaryOperator::Negate,
            operand,
        } => is_number_literal(operand),
        _ => false,
    }
}
