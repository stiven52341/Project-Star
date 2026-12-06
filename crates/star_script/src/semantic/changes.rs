//! What a piece of code may change, read from its syntax before it is
//! checked: the names it assigns and whether it waits. It tells which checks
//! a loop or an `if` may undo (see the narrowing module).

use crate::ast::{Block, ElseBranch, Expr, ExprKind, IfStatement, StatementKind};

/// The names a piece of code assigns (`x = …`, `self.x = …`) and whether it
/// has an `await`.
#[derive(Debug, Default)]
pub(super) struct Changes {
    assigned: Vec<String>,
    waits: bool,
}

impl Changes {
    /// What `block` may change.
    pub(super) fn of_block(block: &Block) -> Self {
        let mut changes = Self::default();
        changes.block(block);
        changes
    }

    /// What `expression` may change: expressions assign nothing, but they
    /// may wait.
    pub(super) fn of_expression(expression: &Expr) -> Self {
        let mut changes = Self::default();
        changes.expression(expression);
        changes
    }

    /// What an `if` may change, condition and branches.
    pub(super) fn of_if(if_statement: &IfStatement) -> Self {
        let mut changes = Self::default();
        changes.if_statement(if_statement);
        changes
    }

    /// What a loop may change before its condition is checked again.
    pub(super) fn of_loop(condition: Option<&Expr>, body: &Block) -> Self {
        let mut changes = Self::of_block(body);
        if let Some(condition) = condition {
            changes.expression(condition);
        }
        changes
    }

    /// Whether something called `name` is assigned.
    pub(super) fn assigns(&self, name: &str) -> bool {
        self.assigned.iter().any(|assigned| assigned == name)
    }

    /// Whether the code waits, letting other code run.
    pub(super) const fn waits(&self) -> bool {
        self.waits
    }

    fn block(&mut self, block: &Block) {
        for statement in &block.statements {
            self.statement(&statement.kind);
        }
    }

    fn statement(&mut self, statement: &StatementKind) {
        match statement {
            StatementKind::Variable(variable) => {
                if let Some(value) = &variable.initializer {
                    self.expression(value);
                }
            }
            StatementKind::Assignment { target, value, .. } => {
                self.assignment_target(target);
                self.expression(value);
            }
            StatementKind::Expression(expression) | StatementKind::Return(Some(expression)) => {
                self.expression(expression);
            }
            StatementKind::If(if_statement) => self.if_statement(if_statement),
            StatementKind::While { condition, body } => {
                self.expression(condition);
                self.block(body);
            }
            StatementKind::For { iterable, body, .. } => {
                self.expression(iterable);
                self.block(body);
            }
            StatementKind::Return(None) | StatementKind::Break | StatementKind::Continue => {}
        }
    }

    fn if_statement(&mut self, if_statement: &IfStatement) {
        self.expression(&if_statement.condition);
        self.block(&if_statement.then_block);
        match &if_statement.else_branch {
            Some(ElseBranch::Block(block)) => self.block(block),
            Some(ElseBranch::If(nested)) => self.if_statement(nested),
            None => {}
        }
    }

    /// Records the name `target` assigns, if a check could have narrowed it.
    fn assignment_target(&mut self, target: &Expr) {
        match &target.kind {
            ExprKind::Name(name) => self.assigned.push(name.clone()),
            ExprKind::Member { object, name, .. } if matches!(object.kind, ExprKind::SelfValue) => {
                self.assigned.push(name.text.clone());
            }
            _ => self.expression(target),
        }
    }

    fn expression(&mut self, expression: &Expr) {
        match &expression.kind {
            ExprKind::Literal(_) | ExprKind::Name(_) | ExprKind::SelfValue | ExprKind::Super => {}
            ExprKind::Await(value) => {
                self.waits = true;
                self.expression(value);
            }
            ExprKind::Unary { operand: value, .. }
            | ExprKind::TypeTest { value, .. }
            | ExprKind::Cast { value, .. }
            | ExprKind::Member { object: value, .. }
            | ExprKind::NotNull(value) => self.expression(value),
            ExprKind::Binary { left, right, .. }
            | ExprKind::Index {
                object: left,
                index: right,
            } => {
                self.expression(left);
                self.expression(right);
            }
            ExprKind::Call { callee, arguments } => {
                self.expression(callee);
                self.expressions(arguments);
            }
            ExprKind::Array(elements) => self.expressions(elements),
        }
    }

    fn expressions(&mut self, expressions: &[Expr]) {
        for expression in expressions {
            self.expression(expression);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ast::MemberKind;
    use crate::parse_source;

    /// What the body of `f` in `class T { func f() { <body> } }` may change.
    fn changes_of(body: &str) -> Changes {
        let file = parse_source(&format!("class T {{\n async func f() {{\n{body}\n}}\n}}"))
            .expect("valid syntax");
        let MemberKind::Method(method) = &file.classes[0].members[0].kind else {
            panic!("a method");
        };
        Changes::of_block(&method.body)
    }

    #[test]
    fn assignments_name_what_they_change() {
        let changes = changes_of("x = 1\nself.body = null\nlist[0] = 2\nother.speed = 3");
        assert!(changes.assigns("x"));
        assert!(changes.assigns("body"));
        assert!(!changes.assigns("list"));
        assert!(!changes.assigns("speed"));
        assert!(!changes.waits());
    }

    #[test]
    fn nested_code_is_read_too() {
        let changes = changes_of("while true { if ready { for i in 0..3 { lives = i } } }");
        assert!(changes.assigns("lives"));
    }

    #[test]
    fn awaits_anywhere_are_found() {
        assert!(changes_of("if ready { const a = 1 + await self.load() }").waits());
        assert!(changes_of("Debug.print([await self.load()].length().to_string())").waits());
    }
}
