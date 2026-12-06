//! What a condition proves about locals and fields of `self`, such as
//! `x != null`, and what undoes it.
//!
//! A check holds until what it checked may have changed: an assignment to
//! it, or, for a field, an `await` (other code runs while it waits). Calls
//! do not undo it, as in TypeScript: a method that sets the field back to
//! `null` is caught while playing instead, because every read that relies
//! on a check of a field or a `var` checks it again (decision 90).

use super::changes::Changes;
use super::checker::Checker;
use super::{ClassId, LocalId, Resolution, Type};
use crate::ast::{BinaryOperator, Expr, ExprKind, Literal, UnaryOperator};

/// What a check can narrow: a local, or a field of `self`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Place {
    /// A local variable, parameter or loop variable.
    Local(LocalId),
    /// A field, read on `self` (`self.body` or `body`).
    Field {
        /// The class that declares it.
        class: ClassId,
        /// Its position among the class's fields.
        index: usize,
    },
}

/// A narrower type known for a place.
pub(super) type Fact = (Place, Type);

impl Checker<'_> {
    /// Narrower types that hold while `condition` evaluates to `when`.
    ///
    /// Must be called after `condition` was checked, since it reads what the
    /// names in it resolved to.
    pub(super) fn facts(&self, condition: &Expr, when: bool) -> Vec<Fact> {
        match &condition.kind {
            ExprKind::Unary {
                operator: UnaryOperator::Not,
                operand,
            } => self.facts(operand, !when),
            ExprKind::Binary {
                operator: BinaryOperator::And,
                left,
                right,
            } if when => self.both_facts(left, right, true),
            ExprKind::Binary {
                operator: BinaryOperator::Or,
                left,
                right,
            } if !when => self.both_facts(left, right, false),
            ExprKind::Binary {
                operator: operator @ (BinaryOperator::Equal | BinaryOperator::NotEqual),
                left,
                right,
            } => {
                let proves_not_null = (*operator == BinaryOperator::NotEqual) == when;
                let compared = match (is_null(left), is_null(right)) {
                    (false, true) => left,
                    (true, false) => right,
                    _ => return Vec::new(),
                };
                if !proves_not_null {
                    return Vec::new();
                }
                self.checked_place(compared)
                    .map(|(place, ty)| (place, ty.non_null()))
                    .into_iter()
                    .collect()
            }
            ExprKind::TypeTest { value, type_ref } if when => {
                let Ok(tested @ Type::Class(_)) = self.find_type(type_ref) else {
                    return Vec::new();
                };
                self.checked_place(value)
                    .map(|(place, _)| (place, tested))
                    .into_iter()
                    .collect()
            }
            _ => Vec::new(),
        }
    }

    fn both_facts(&self, left: &Expr, right: &Expr, when: bool) -> Vec<Fact> {
        let mut facts = self.facts(left, when);
        facts.extend(self.facts(right, when));
        facts
    }

    /// The place `expression` reads and its current type, if a check can
    /// narrow it.
    fn checked_place(&self, expression: &Expr) -> Option<(Place, Type)> {
        let place = self.place_of(expression)?;
        let ty = self.analysis.expression(expression)?.ty.clone();
        Some((place, ty))
    }

    /// The place `expression` names: a local (`x`) or a field of `self`
    /// (`self.body` or `body`). Must be called after it was checked.
    pub(super) fn place_of(&self, expression: &Expr) -> Option<Place> {
        let names_a_place = match &expression.kind {
            ExprKind::Name(_) => true,
            ExprKind::Member {
                object, null_safe, ..
            } => !null_safe && matches!(object.kind, ExprKind::SelfValue),
            _ => false,
        };
        if !names_a_place {
            return None;
        }
        match self.analysis.expression(expression)?.resolution? {
            Resolution::Local(id) => Some(Place::Local(id)),
            Resolution::Field { class, index } => Some(Place::Field { class, index }),
            _ => None,
        }
    }

    /// `found`, the type of `expression` here, or its declared type if it
    /// is a place that may be `null` by declaration, for `?.`, `??`,
    /// `== null` and `!`: after a check, writing them is not a mistake, so
    /// they read the place as declared.
    pub(super) fn as_declared(&mut self, expression: &Expr, found: Type) -> Type {
        let Some(place) = self.place_of(expression) else {
            return found;
        };
        let declared = self.declared_place_type(place);
        if !declared.is_nullable() || declared == found {
            return found;
        }
        let resolution = self
            .analysis
            .expression(expression)
            .and_then(|info| info.resolution);
        self.analysis
            .record(expression, declared.clone(), resolution);
        declared
    }

    fn declared_place_type(&self, place: Place) -> Type {
        match place {
            Place::Local(id) => self.declared_type(id),
            Place::Field { class, index } => self
                .analysis
                .classes
                .class(class)
                .fields
                .get(index)
                .map_or(Type::Error, |field| field.ty.clone()),
        }
    }

    /// `facts` without what `changes` may undo: places it assigns, and
    /// fields if it waits.
    pub(super) fn settled(&self, facts: Vec<Fact>, changes: &Changes) -> Vec<Fact> {
        facts
            .into_iter()
            .filter(|(place, _)| !self.may_change(*place, changes))
            .collect()
    }

    /// Forgets what is known about the places `changes` may change: before
    /// a loop, whose body runs again after it changed them.
    pub(super) fn forget_changes(&mut self, changes: &Changes) {
        let undone: Vec<Place> = self
            .known_places()
            .into_iter()
            .filter(|place| self.may_change(*place, changes))
            .collect();
        self.forget(|place| !undone.contains(place));
    }

    /// Forgets what is known about the fields: after an `await`.
    pub(super) fn forget_fields(&mut self) {
        self.forget(|place| matches!(place, Place::Local(_)));
    }

    fn may_change(&self, place: Place, changes: &Changes) -> bool {
        let is_field = matches!(place, Place::Field { .. });
        (is_field && changes.waits()) || changes.assigns(&self.place_name(place))
    }

    /// The name a place is written with.
    pub(super) fn place_name(&self, place: Place) -> String {
        match place {
            Place::Local(id) => self
                .analysis
                .local(id)
                .map(|local| local.name.clone())
                .unwrap_or_default(),
            Place::Field { class, index } => self
                .analysis
                .classes
                .class(class)
                .fields
                .get(index)
                .map(|field| field.name.clone())
                .unwrap_or_default(),
        }
    }
}

pub(super) const fn is_null(expression: &Expr) -> bool {
    matches!(expression.kind, ExprKind::Literal(Literal::Null))
}
