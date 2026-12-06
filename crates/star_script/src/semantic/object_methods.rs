//! The methods every class has (decision 92): `equals`, which `==` runs,
//! and `to_string()`.
//!
//! A class without a base gets `func equals(other: Class) -> bool` (true
//! only for the same object) and `func to_string() -> string` (its class
//! and public fields), unless it writes its own with `override` and that
//! same form. Its subclasses inherit them and may override them as any
//! method. Engine classes give theirs (see natives).

use super::checker::Checker;
use super::natives::{EQUALS_METHOD, TO_STRING_METHOD, equals_method, to_string_method};
use super::{ClassId, Execution, MethodInfo, SemanticErrorKind};

impl Checker<'_> {
    /// Gives the class `id` the methods every class has, if it has no
    /// base: those it wrote, checked against the form every class gives
    /// them, or the default ones.
    pub(super) fn give_object_methods(&mut self, id: ClassId) {
        if self.analysis.classes.class(id).base.is_some() {
            return;
        }
        for expected in [equals_method(id), to_string_method()] {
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
        let form = if expected.name == EQUALS_METHOD {
            format!("func {EQUALS_METHOD}(other: {class}) -> bool")
        } else {
            format!("func {TO_STRING_METHOD}() -> string")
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
