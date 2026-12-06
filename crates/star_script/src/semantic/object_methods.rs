//! The methods every class has (decision 92): `equals`, which `==` runs,
//! `to_string()` and `copy()`.
//!
//! A class without a base gets `func equals(other: Class) -> bool` (true
//! only for the same object), `func to_string() -> string` (its class and
//! public fields) and `func copy() -> Class` (a shallow copy), unless it
//! writes its own with `override` and that same form. A call of `copy()`
//! gives an object of the receiver's class. Its subclasses inherit them and may override them as any
//! method. Engine classes give theirs (see natives).

use super::checker::Checker;
use super::natives::{
    COPY_METHOD, EQUALS_METHOD, TO_STRING_METHOD, copy_method, equals_method, to_string_method,
};
use super::{ClassId, ClassTable, Execution, MethodInfo, SemanticErrorKind, Type};

impl Checker<'_> {
    /// Gives the class `id` the methods every class has, if it has no
    /// base: those it wrote, checked against the form every class gives
    /// them, or the default ones.
    pub(super) fn give_object_methods(&mut self, id: ClassId) {
        if self.analysis.classes.class(id).base.is_some() {
            return;
        }
        for expected in [equals_method(id), to_string_method(), copy_method(id)] {
            self.give_object_method(id, expected);
        }
    }

    fn give_object_method(&mut self, id: ClassId, expected: MethodInfo) {
        let class = self.analysis.classes.class(id);
        let name = expected.name.clone();
        let other_member = class
            .fields
            .iter()
            .map(|field| (&field.name, field.span))
            .chain(
                class
                    .constants
                    .iter()
                    .map(|constant| (&constant.name, constant.span)),
            );
        if let Some((_, span)) = other_member
            .into_iter()
            .find(|(member, _)| **member == name)
        {
            let kind = self.form_mismatch(id, &expected);
            self.error(kind, span);
            return;
        }
        let written = class.methods.iter().position(|method| method.name == name);
        let Some(index) = written else {
            self.analysis.classes.class_mut(id).methods.push(expected);
            return;
        };
        let method = &class.methods[index];
        let problem = if !method.is_override {
            Some(SemanticErrorKind::ImplicitMethodWithoutOverride(name))
        } else if !keeps_the_form(method, &expected) {
            Some(self.form_mismatch(id, &expected))
        } else {
            None
        };
        if let (Some(problem), Some(span)) = (problem, method.span) {
            self.error(problem, span);
        }
        // It redefines no method of a base: for the rest of the analysis
        // and the code, it is where the method starts.
        self.analysis.classes.class_mut(id).methods[index].is_override = false;
    }

    /// The error for a member named as `expected` in another form.
    fn form_mismatch(&self, id: ClassId, expected: &MethodInfo) -> SemanticErrorKind {
        let class = &self.analysis.classes.class(id).name;
        let form = match expected.name.as_str() {
            EQUALS_METHOD => format!("func {EQUALS_METHOD}(other: {class}) -> bool"),
            COPY_METHOD => format!("func {COPY_METHOD}() -> {class}"),
            _ => format!("func {TO_STRING_METHOD}() -> string"),
        };
        SemanticErrorKind::ImplicitMethodMismatch {
            name: expected.name.clone(),
            form,
        }
    }
}

/// Whether `method` has the form of `expected`: an instance method that
/// runs at once, with the same parameters and result.
fn keeps_the_form(method: &MethodInfo, expected: &MethodInfo) -> bool {
    !method.is_static
        && !method.is_private
        && method.execution == Execution::Direct
        && method.has_same_signature(expected)
}

/// The class a call of `method` on an object of `receiver` gives, if it is
/// the `copy()` every class has and `receiver` is a subclass of the class
/// that gave it: the copy is of the receiver's class (a `copy()` a class
/// wrote that gives another is a runtime error).
#[must_use]
pub fn copied_class(
    classes: &ClassTable,
    receiver: ClassId,
    method: &MethodInfo,
) -> Option<ClassId> {
    let root = classes.ancestors(receiver).last()?;
    let is_copy = method.name == COPY_METHOD
        && !method.is_static
        && method.parameters.is_empty()
        && method.return_type == Type::Class(root);
    (is_copy && receiver != root).then_some(receiver)
}
