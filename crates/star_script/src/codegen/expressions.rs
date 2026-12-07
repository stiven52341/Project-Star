//! Expressions: each becomes a Rust expression that yields an owned value.

use super::conversions::{NONE, Proof, RC, RUNTIME, SOME, number_type, read_variable};
use super::names::ident;
use super::statements::Body;
use super::{Result, internal};
use crate::Span;
use crate::ast::{BinaryOperator, Expr, ExprKind, Literal, Name, UnaryOperator};
use crate::semantic::{ClassId, ClassOrigin, LocalId, Resolution, Type, vector_constant};

impl Body<'_> {
    /// The Rust code of `expression`, a value of the type analysis recorded.
    pub(super) fn expression(&self, expression: &Expr) -> Result<String> {
        let span = expression.span;
        match &expression.kind {
            ExprKind::Literal(literal) => {
                Ok(literal_code(literal, self.context.type_of(expression)?))
            }
            ExprKind::Name(name) => self.name(expression, name),
            ExprKind::SelfValue => Ok(self_reference()),
            ExprKind::Super => Err(internal("`super` used as a value", span)),
            ExprKind::Unary { operator, operand } => self.unary(*operator, operand),
            ExprKind::Binary {
                operator,
                left,
                right,
            } => self.binary(expression, *operator, left, right),
            ExprKind::TypeTest { value, .. } => self.type_test(expression, value),
            ExprKind::Cast { value, .. } => self.cast(expression, value),
            ExprKind::Call { callee, arguments } => self.call(callee, arguments),
            ExprKind::Member {
                object,
                name,
                null_safe,
            } => self.member(expression, object, name, *null_safe),
            ExprKind::Index { object, index } => Ok(format!(
                "({}).get({})",
                self.expression(object)?,
                self.expression(index)?
            )),
            ExprKind::Array(elements) => self.array(expression, elements),
            ExprKind::Await(value) => Ok(format!("({}).await", self.expression(value)?)),
            ExprKind::NotNull(value) => {
                Ok(format!("{RUNTIME}::not_null({})", self.expression(value)?))
            }
        }
    }

    /// `expression` converted to `ty`, where analysis allows that.
    pub(super) fn value_as(&self, expression: &Expr, ty: &Type) -> Result<String> {
        let code = self.expression(expression)?;
        let found = self.context.type_of(expression)?;
        self.context.coerce(code, found, ty, expression.span)
    }

    /// The fields that `class` declares, of `self`.
    pub(super) fn own_fields(&self, class: ClassId) -> String {
        format!(
            "{}::HasFields::fields(&**this_)",
            self.context.class_path(class)
        )
    }

    /// The fields that `class` declares, of the object `object`.
    pub(super) fn fields_of(&self, class: ClassId, object: &str) -> String {
        format!(
            "{}::HasFields::fields(&*({object}))",
            self.context.class_path(class)
        )
    }

    /// The Rust name of a field.
    pub(super) fn field_name(&self, class: ClassId, index: usize, span: Span) -> Result<String> {
        self.context
            .analysis
            .classes()
            .class(class)
            .fields
            .get(index)
            .map(|field| ident(&field.name))
            .ok_or_else(|| internal("unknown field", span))
    }

    /// The value of a constant: `crate::classes::Player::Methods::MAX_LIVES()`,
    /// or, for one of a vector class, a new vector (`Vec2::new(0.0, 1.0)`).
    pub(super) fn constant(&self, class: ClassId, index: usize, span: Span) -> Result<String> {
        let info = self.context.analysis.classes().class(class);
        let constant = info
            .constants
            .get(index)
            .ok_or_else(|| internal("unknown constant", span))?;
        let path = self.context.class_path(class);
        if info.origin == ClassOrigin::Native {
            let components = vector_constant(&info.name, &constant.name)
                .ok_or_else(|| internal("unknown engine constant", span))?;
            let components: Vec<String> = components
                .iter()
                .map(|component| format!("{component:?}_f32"))
                .collect();
            return Ok(format!("{path}::new({})", components.join(", ")));
        }
        Ok(format!("{path}::Methods::{}()", ident(&constant.name)))
    }

    // --- Names and members ---

    fn name(&self, expression: &Expr, name: &str) -> Result<String> {
        let span = expression.span;
        match self.context.resolution(expression)? {
            Resolution::Local(id) => self.local(id, name, self.context.type_of(expression)?, span),
            Resolution::Field { class, index } => {
                if let Some(property) = self.vector_property(class, index) {
                    let of_self = |owner: ClassId| self.own_fields(owner);
                    return self.read_vector_property(&property, &of_self, span);
                }
                let code = format!(
                    "{}.{}.get()",
                    self.own_fields(class),
                    self.field_name(class, index, span)?
                );
                self.narrowed_field(code, expression, class, index)
            }
            Resolution::Constant { class, index } => self.constant(class, index, span),
            _ => Err(internal("name that is not a value", span)),
        }
    }

    /// Reads a field, narrowed to what analysis proved about it here.
    fn narrowed_field(
        &self,
        code: String,
        expression: &Expr,
        class: ClassId,
        index: usize,
    ) -> Result<String> {
        let span = expression.span;
        let field = self
            .context
            .analysis
            .classes()
            .class(class)
            .fields
            .get(index)
            .ok_or_else(|| internal("unknown field", span))?;
        let known = self.context.type_of(expression)?;
        let proof = Proof::Rechecked(&field.name);
        self.context.narrow(code, &field.ty, known, proof, span)
    }

    /// Reads a local, narrowed to what analysis proved about it here.
    fn local(&self, id: LocalId, name: &str, known: &Type, span: Span) -> Result<String> {
        let local = self
            .context
            .analysis
            .local(id)
            .ok_or_else(|| internal("unknown local", span))?;
        let code = read_variable(&ident(name), &local.ty);
        let proof = if local.is_mutable {
            Proof::Rechecked(name)
        } else {
            Proof::Unchangeable
        };
        self.context.narrow(code, &local.ty, known, proof, span)
    }

    fn member(
        &self,
        expression: &Expr,
        object: &Expr,
        name: &Name,
        null_safe: bool,
    ) -> Result<String> {
        let span = name.span;
        let resolution = self.context.resolution(expression)?;
        if let Resolution::Constant { class, index } = resolution {
            let constant = self.constant(class, index, span)?;
            return Ok(match self.context.resolution(object) {
                Ok(Resolution::Class(_)) => constant,
                // Through an object: it is still evaluated, for its effects.
                _ => format!("{{ let _ = {}; {constant} }}", self.expression(object)?),
            });
        }
        let Resolution::Field { class, index } = resolution else {
            return Err(internal("member that is not a value", span));
        };
        let object_code = self.expression(object)?;
        if let Some(property) = self.vector_property(class, index) {
            let holder = if null_safe { "value_" } else { "owner_" };
            let of_object = |owner: ClassId| self.fields_of(owner, holder);
            let read = self.read_vector_property(&property, &of_object, span)?;
            return Ok(if null_safe {
                format!("({object_code}).map(|value_| {read})")
            } else {
                format!("{{ let owner_ = {object_code}; {read} }}")
            });
        }
        let field = self.field_name(class, index, span)?;
        if !null_safe {
            let code = format!("{}.{field}.get()", self.fields_of(class, &object_code));
            return self.narrowed_field(code, expression, class, index);
        }
        let read = format!("{}.{field}.get()", self.fields_of(class, "value_"));
        let field_type = &self.context.analysis.classes().class(class).fields[index].ty;
        let adapter = if field_type.is_nullable() {
            "and_then"
        } else {
            "map"
        };
        Ok(format!("({object_code}).{adapter}(|value_| {read})"))
    }

    // --- Operators ---

    fn unary(&self, operator: UnaryOperator, operand: &Expr) -> Result<String> {
        let ty = self.context.type_of(operand)?;
        if let (UnaryOperator::Negate, ExprKind::Literal(Literal::Integer(value)), Some(suffix)) =
            (operator, &operand.kind, integer_type(ty))
        {
            // Whole, so that `-32768` is a valid `short`.
            return Ok(format!("(-{value}_{suffix})"));
        }
        let code = self.expression(operand)?;
        if let Type::Class(class) = ty
            && self.context.analysis.classes().is_vector(ty)
        {
            return Ok(format!(
                "{}::negated_(&({code}))",
                self.context.class_path(*class)
            ));
        }
        Ok(match (operator, ty) {
            (UnaryOperator::Negate, integer) if integer.is_integer() => {
                format!("({code}).wrapping_neg()")
            }
            (UnaryOperator::Negate, _) => format!("(-({code}))"),
            (UnaryOperator::Not, _) => format!("(!({code}))"),
        })
    }

    fn binary(
        &self,
        expression: &Expr,
        operator: BinaryOperator,
        left: &Expr,
        right: &Expr,
    ) -> Result<String> {
        match operator {
            BinaryOperator::Coalesce => self.coalesce(expression, left, right),
            BinaryOperator::Equal | BinaryOperator::NotEqual => {
                let equal = self.equality(left, right)?;
                Ok(if operator == BinaryOperator::Equal {
                    equal
                } else {
                    format!("(!{equal})")
                })
            }
            BinaryOperator::Range => Err(internal("range outside `for`", expression.span)),
            BinaryOperator::And
            | BinaryOperator::Or
            | BinaryOperator::Less
            | BinaryOperator::LessEqual
            | BinaryOperator::Greater
            | BinaryOperator::GreaterEqual => {
                let (left, right) = self.common_operands(left, right)?;
                Ok(format!("(({left}) {} ({right}))", operator.symbol()))
            }
            BinaryOperator::Add
            | BinaryOperator::Subtract
            | BinaryOperator::Multiply
            | BinaryOperator::Divide
            | BinaryOperator::Remainder => {
                let ty = self.context.type_of(expression)?;
                if self.context.analysis.classes().is_vector(ty) {
                    let left_is_vector = self.context.type_of(left)? == ty;
                    let left = self.vector_operand(left)?;
                    let right = self.vector_operand(right)?;
                    let left_side = (left.as_str(), left_is_vector);
                    return self.vector_arithmetic(
                        operator,
                        ty,
                        left_side,
                        &right,
                        expression.span,
                    );
                }
                let left = self.value_as(left, ty)?;
                let right = self.value_as(right, ty)?;
                arithmetic(operator, ty, &left, &right, expression.span)
            }
        }
    }

    /// Both sides of an operator, numbers converted to the type they meet in
    /// (`small < count`: `small` as an `int`).
    pub(super) fn common_operands(&self, left: &Expr, right: &Expr) -> Result<(String, String)> {
        let left_type = self.context.type_of(left)?;
        match left_type.common_number(self.context.type_of(right)?) {
            Some(common) => Ok((
                self.value_as(left, &common)?,
                self.value_as(right, &common)?,
            )),
            None => Ok((self.expression(left)?, self.expression(right)?)),
        }
    }

    /// `value ?? fallback`
    fn coalesce(&self, expression: &Expr, left: &Expr, right: &Expr) -> Result<String> {
        let result = self.context.type_of(expression)?;
        let value = self.expression(left)?;
        let fallback = self.value_as(right, result)?;
        // A `match`, not a closure: the fallback may `await`.
        let found = if result.is_nullable() {
            format!("{SOME}(value_)")
        } else {
            "value_".to_owned()
        };
        Ok(format!(
            "match {value} {{ {SOME}(value_) => {found}, {NONE} => {fallback} }}"
        ))
    }

    /// `left == right`: both sides as the same type, then compared as
    /// StarScript does (values by content, objects by identity).
    fn equality(&self, left: &Expr, right: &Expr) -> Result<String> {
        let null_check = |other: &Expr| -> Result<String> {
            Ok(format!("({}).is_none()", self.expression(other)?))
        };
        match (is_null(left), is_null(right)) {
            (true, true) => return Ok("true".to_owned()),
            (false, true) => return null_check(left),
            (true, false) => return null_check(right),
            (false, false) => {}
        }
        let left_type = self.context.type_of(left)?;
        let right_type = self.context.type_of(right)?;
        let common = if self
            .context
            .analysis
            .classes()
            .is_assignable(left_type, right_type)
        {
            right_type
        } else {
            left_type
        };
        Ok(format!(
            "{RUNTIME}::StarEq::star_eq(&({}), &({}))",
            self.value_as(left, common)?,
            self.value_as(right, common)?
        ))
    }

    /// `value is Class`
    fn type_test(&self, expression: &Expr, value: &Expr) -> Result<String> {
        let ExprKind::TypeTest { type_ref, .. } = &expression.kind else {
            return Err(internal("type test expected", expression.span));
        };
        let tested = self
            .context
            .analysis
            .classes()
            .find(&type_ref.to_string())
            .ok_or_else(|| internal("unknown tested class", type_ref.span))?;
        let code = self.expression(value)?;
        let cast = self.context.cast_function(tested);
        Ok(if self.context.type_of(value)?.is_nullable() {
            format!("({code}).is_some_and(|value_| {cast}(value_).is_some())")
        } else {
            format!("{cast}({code}).is_some()")
        })
    }

    /// `value as Type`
    fn cast(&self, expression: &Expr, value: &Expr) -> Result<String> {
        let span = expression.span;
        let target = self.context.type_of(expression)?;
        let from = self.context.type_of(value)?;
        let code = self.expression(value)?;
        match (from, target) {
            _ if from == target => Ok(code),
            // Rust's `as` between integers keeps the lowest bits (it wraps
            // around), and from `float` it drops the decimals and saturates.
            (from, target) if from.is_numeric() && target.is_numeric() => {
                let rust = number_type(target).unwrap_or_default();
                Ok(format!("(({code}) as {rust})"))
            }
            _ => {
                let (Some(from_class), Some(to_class)) = (from.class(), target.class()) else {
                    return Err(internal("cast between unrelated types", span));
                };
                if self
                    .context
                    .analysis
                    .classes()
                    .is_subclass(from_class, to_class)
                {
                    self.context.coerce(code, from, target, span)
                } else {
                    Ok(self.context.downcast(&code, from, to_class))
                }
            }
        }
    }

    /// `[a, b, c]`
    fn array(&self, expression: &Expr, elements: &[Expr]) -> Result<String> {
        let Type::List(element) = self.context.type_of(expression)? else {
            return Err(internal("list without a list type", expression.span));
        };
        let items = elements
            .iter()
            .map(|item| self.value_as(item, element))
            .collect::<Result<Vec<_>>>()?;
        Ok(format!(
            "{RUNTIME}::List::from_vec(::std::vec![{}])",
            items.join(", ")
        ))
    }
}

/// `self`, as a new reference.
pub(super) fn self_reference() -> String {
    format!("{RC}::clone(this_)")
}

/// `left operator right` for numbers, or `+` for texts. Integers wrap around
/// on overflow, so debug and release builds give the same results.
impl Body<'_> {
    /// A side of an operation with a vector: the vector, or the number that
    /// scales it as a `float`.
    pub(super) fn vector_operand(&self, side: &Expr) -> Result<String> {
        let ty = self.context.type_of(side)?;
        if self.context.analysis.classes().is_vector(ty) {
            self.expression(side)
        } else {
            self.value_as(side, &Type::Float)
        }
    }

    /// `left operator right` giving the vector type `ty`: the code of each
    /// side, a vector or a number already made a `float`, and whether the
    /// left one is the vector.
    pub(super) fn vector_arithmetic(
        &self,
        operator: BinaryOperator,
        ty: &Type,
        (left, left_is_vector): (&str, bool),
        right: &str,
        span: Span,
    ) -> Result<String> {
        let Type::Class(class) = ty else {
            return Err(internal("vector arithmetic without a vector", span));
        };
        let path = self.context.class_path(*class);
        let (vector, factor) = if left_is_vector {
            (left, right)
        } else {
            (right, left)
        };
        Ok(match operator {
            BinaryOperator::Add => format!("{path}::plus_(&({left}), &({right}))"),
            BinaryOperator::Subtract => format!("{path}::minus_(&({left}), &({right}))"),
            BinaryOperator::Multiply => format!("{path}::times_(&({vector}), {factor})"),
            BinaryOperator::Divide => format!("{path}::divided_(&({vector}), {factor})"),
            _ => return Err(internal("vector arithmetic with another operator", span)),
        })
    }
}

pub(super) fn arithmetic(
    operator: BinaryOperator,
    ty: &Type,
    left: &str,
    right: &str,
    span: Span,
) -> Result<String> {
    Ok(match (ty, operator) {
        (integer, operator) if integer.is_integer() => integer_arithmetic(operator, left, right),
        (Type::String, BinaryOperator::Add) => format!("{RUNTIME}::concat({left}, &({right}))"),
        (Type::Float | Type::Double, _) => format!("(({left}) {} ({right}))", operator.symbol()),
        _ => return Err(internal("arithmetic on a non-numeric type", span)),
    })
}

/// `left operator right` between integers of one type.
fn integer_arithmetic(operator: BinaryOperator, left: &str, right: &str) -> String {
    match operator {
        BinaryOperator::Add => format!("({left}).wrapping_add({right})"),
        BinaryOperator::Subtract => format!("({left}).wrapping_sub({right})"),
        BinaryOperator::Multiply => format!("({left}).wrapping_mul({right})"),
        BinaryOperator::Divide => format!("{RUNTIME}::int_divide({left}, {right})"),
        _ => format!("{RUNTIME}::int_remainder({left}, {right})"),
    }
}

/// The Rust type of an integer type.
fn integer_type(ty: &Type) -> Option<&'static str> {
    ty.is_integer().then(|| number_type(ty)).flatten()
}

fn literal_code(literal: &Literal, ty: &Type) -> String {
    match literal {
        // An integer literal where a decimal is needed: `var speed: float = 2`.
        #[allow(clippy::cast_precision_loss)] // Literals that large are not exact decimals anyway.
        Literal::Integer(value) if !ty.is_integer() => decimal_literal(*value as f64, ty),
        Literal::Integer(value) => format!("{value}_{}", integer_type(ty).unwrap_or("i32")),
        Literal::Float(value) => decimal_literal(*value, ty),
        Literal::String(text) => format!("::std::string::String::from({text:?})"),
        Literal::Bool(value) => value.to_string(),
        Literal::Null => NONE.to_owned(),
    }
}

/// A literal of `ty`, `double` or else `float`. Values too large for it
/// become infinity, as when converting them at run time.
fn decimal_literal(value: f64, ty: &Type) -> String {
    let (suffix, text, finite) = if *ty == Type::Double {
        ("f64", format!("{value:?}"), value.is_finite())
    } else {
        #[allow(clippy::cast_possible_truncation)] // `float` is `f32` by design.
        let value = value as f32;
        ("f32", format!("{value:?}"), value.is_finite())
    };
    if finite {
        format!("{text}_{suffix}")
    } else if value > 0.0 {
        format!("{suffix}::INFINITY")
    } else {
        format!("{suffix}::NEG_INFINITY")
    }
}

const fn is_null(expression: &Expr) -> bool {
    matches!(expression.kind, ExprKind::Literal(Literal::Null))
}
