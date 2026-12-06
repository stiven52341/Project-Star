//! `equals`, which every class has and `==` runs (decision 92).
//!
//! A class without a base gets `func equals(other: Class) -> bool`: true
//! only for the same object, unless the class writes its own with
//! `override` and that same form. Its subclasses inherit it and may
//! override it as any method. Engine classes give theirs (see natives).

use super::checker::Checker;
use super::natives::{EQUALS_METHOD, equals_method};
use super::{ClassId, Execution, MethodInfo, SemanticErrorKind};

impl Checker<'_> {
    /// Gives `equals` to the class `id` if it has no base: the one it
    /// wrote, checked against the form every class gives it, or the
    /// default one.
    pub(super) fn give_equals(&mut self, id: ClassId) {
        let class = self.analysis.classes.class(id);
        if class.base.is_some() {
            return;
        }
        let expected = equals_method(id);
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
            .find(|(name, _)| *name == EQUALS_METHOD)
        {
            let kind = self.equals_mismatch(id);
            self.error(kind, span);
            return;
        }
        let written = class
            .methods
            .iter()
            .position(|method| method.name == EQUALS_METHOD);
        let Some(index) = written else {
            self.analysis.classes.class_mut(id).methods.push(expected);
            return;
        };
        let method = &class.methods[index];
        let problem = if !method.is_override {
            Some(SemanticErrorKind::ImplicitMethodWithoutOverride(
                EQUALS_METHOD.to_owned(),
            ))
        } else if !keeps_the_form(method, &expected) {
            Some(self.equals_mismatch(id))
        } else {
            None
        };
        if let (Some(problem), Some(span)) = (problem, method.span) {
            self.error(problem, span);
        }
        // It redefines no method of a base: for the rest of the analysis
        // and the code, it is where `equals` starts.
        self.analysis.classes.class_mut(id).methods[index].is_override = false;
    }

    fn equals_mismatch(&self, id: ClassId) -> SemanticErrorKind {
        let class = &self.analysis.classes.class(id).name;
        SemanticErrorKind::ImplicitMethodMismatch {
            name: EQUALS_METHOD.to_owned(),
            form: format!("func {EQUALS_METHOD}(other: {class}) -> bool"),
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
