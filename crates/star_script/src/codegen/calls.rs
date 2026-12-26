//! Calls: methods (overridable or not), constructors, builtin methods and
//! the methods of engine classes.

use super::conversions::{NONE, RC, RUNTIME, SOME};
use super::expressions::self_reference;
use super::names::ident;
use super::statements::{Body, BodyKind};
use super::{Result, internal};
use crate::Span;
use crate::ast::{Expr, ExprKind, Literal};
use crate::semantic::{
    BuiltinMethod, ClassId, ClassOrigin, INPUT_CLASS, MethodInfo, ParameterInfo, Resolution, Type,
    copied_class, is_debug_print,
};

impl Body<'_> {
    /// `callee(arguments)`
    pub(super) fn call(&self, callee: &Expr, arguments: &[Expr]) -> Result<String> {
        match self.context.resolution(callee)? {
            Resolution::Constructor(class) => {
                let info = self.context.analysis.classes().class(class);
                let arguments = self.arguments(info.constructor_parameters(), arguments)?;
                Ok(format!(
                    "{}::new({arguments})",
                    self.context.class_path(class)
                ))
            }
            Resolution::Method { class, index } => {
                self.method_call(callee, class, index, arguments)
            }
            Resolution::Builtin(method) => self.builtin_call(callee, method, arguments),
            _ => Err(internal(
                "call of something that is not callable",
                callee.span,
            )),
        }
    }

    /// The arguments, each converted to its parameter's type.
    pub(super) fn arguments(
        &self,
        parameters: &[ParameterInfo],
        arguments: &[Expr],
    ) -> Result<String> {
        let codes = parameters
            .iter()
            .zip(arguments)
            .map(|(parameter, argument)| self.value_as(argument, &parameter.ty))
            .collect::<Result<Vec<_>>>()?;
        Ok(codes.join(", "))
    }

    /// The text `Debug.print` writes: its `string`, or its number as the
    /// number's `to_string` writes it.
    fn print_argument(&self, arguments: &[Expr], span: Span) -> Result<String> {
        let [message] = arguments else {
            return Err(internal("`print` without one message", span));
        };
        let found = self.context.type_of(message)?;
        if found.is_numeric() {
            let number = self.expression(message)?;
            return Ok(builtin_code(BuiltinMethod::ToString, found, &number, ""));
        }
        self.value_as(message, &Type::String)
    }

    fn method_call(
        &self,
        callee: &Expr,
        class: ClassId,
        index: usize,
        arguments: &[Expr],
    ) -> Result<String> {
        let info = self.context.analysis.classes().class(class);
        let method = info
            .methods
            .get(index)
            .ok_or_else(|| internal("unknown method", callee.span))?;
        if info.origin == ClassOrigin::Native && info.name == INPUT_CLASS {
            return self.input_call(callee, &method.name, arguments);
        }
        if method.is_parallel() && self.kind != BodyKind::Parallel {
            return self.parallel_call(class, &method.name, &method.parameters, arguments);
        }
        let arguments = if is_debug_print(&info.name, &method.name) {
            self.print_argument(arguments, callee.span)?
        } else {
            self.arguments(&method.parameters, arguments)?
        };
        // Static methods of the engine are functions of the runtime; the
        // others belong to an engine class with a generated module.
        if info.origin == ClassOrigin::Native && method.is_static {
            return native_call(&info.name, &method.name, &arguments)
                .ok_or_else(|| internal("unknown engine method", callee.span));
        }
        let path = self.context.class_path(class);
        let name = ident(&method.name);
        if method.is_static {
            return Ok(format!("{path}::Methods::{name}({arguments})"));
        }
        let call = |receiver: &str, receiver_type: &Type| -> Result<String> {
            if method.is_private {
                let receiver = self.context.coerce(
                    receiver.to_owned(),
                    receiver_type,
                    &Type::Class(class),
                    callee.span,
                )?;
                let arguments = with_receiver(format!("&{receiver}"), &arguments);
                return Ok(format!("{path}::Methods::{name}({arguments})"));
            }
            // Through the trait of the class that introduced the method, so
            // that each object runs its own version.
            let owner = self
                .context
                .class_path(self.introducing_class(class, &method.name));
            let arguments = with_receiver(receiver.to_owned(), &arguments);
            let code = format!("{owner}::Object::{name}({arguments})");
            Ok(self.copy_of_receiver(code, receiver_type, method))
        };
        match &callee.kind {
            ExprKind::Name(_) => call(&self_reference(), &Type::Class(self.class)),
            ExprKind::Member { object, .. } if matches!(object.kind, ExprKind::Super) => {
                // The base version, whatever the object overrides.
                let receiver = format!("&({RC}::clone(this_) as {path}::Ref)");
                Ok(format!(
                    "{path}::Methods::{name}({})",
                    with_receiver(receiver, &arguments)
                ))
            }
            ExprKind::Member {
                object, null_safe, ..
            } => {
                let receiver = self.expression(object)?;
                let receiver_type = self.context.type_of(object)?;
                if !null_safe {
                    return call(&receiver, receiver_type);
                }
                // A `match`, not a closure: the arguments may `await`.
                let inner = call("value_", &receiver_type.non_null())?;
                let result = if method.return_type.is_nullable() && !method.is_async() {
                    inner
                } else {
                    format!("{SOME}({inner})")
                };
                Ok(format!(
                    "match {receiver} {{ {SOME}(value_) => {result}, {NONE} => {NONE} }}"
                ))
            }
            _ => Err(internal("method called through an expression", callee.span)),
        }
    }

    /// `code`, a call of `method` on an object of `receiver_type`, as what
    /// it gives: a `copy()` gives an object of the receiver's class, which a
    /// `copy()` a class wrote might not (decision 92).
    fn copy_of_receiver(&self, code: String, receiver_type: &Type, method: &MethodInfo) -> String {
        let classes = self.context.analysis.classes();
        let Some(copied) = receiver_type
            .class()
            .and_then(|receiver| copied_class(classes, receiver, method))
        else {
            return code;
        };
        let copy = self.context.downcast(&code, &method.return_type, copied);
        format!(
            "{RUNTIME}::copy_of_class({copy}, {:?})",
            classes.class(copied).name
        )
    }

    /// A `parallel` function called from a coroutine: a task that runs it
    /// on another thread, with copies of the arguments, and copies its
    /// result back. The work is a plain function, so nothing else crosses.
    fn parallel_call(
        &self,
        class: ClassId,
        name: &str,
        parameters: &[ParameterInfo],
        arguments: &[Expr],
    ) -> Result<String> {
        let sent = parameters
            .iter()
            .zip(arguments)
            .map(|(parameter, argument)| {
                let value = self.value_as(argument, &parameter.ty)?;
                Ok(format!("{RUNTIME}::Plain::send(&{value})"))
            })
            .collect::<Result<Vec<_>>>()?;
        let names: Vec<String> = (0..arguments.len())
            .map(|position| format!("argument{position}_"))
            .collect();
        let received: Vec<String> = names
            .iter()
            .map(|name| format!("{RUNTIME}::Plain::receive({name})"))
            .collect();
        Ok(format!(
            "{RUNTIME}::parallel::run({}, |{}| {}::Methods::{}({}))",
            tuple(&sent),
            tuple(&names),
            self.context.class_path(class),
            ident(name),
            received.join(", ")
        ))
    }

    /// The class that declared `method` first: `class` itself, or the base
    /// whose version it overrides.
    fn introducing_class(&self, class: ClassId, method: &str) -> ClassId {
        let classes = self.context.analysis.classes();
        let mut current = class;
        loop {
            let overrides = classes
                .class(current)
                .methods
                .iter()
                .any(|info| info.name == method && info.is_override);
            let base = classes.class(current).base;
            let found = base.and_then(|base| classes.find_member(base, method));
            match (overrides, found) {
                (true, Some(found)) => current = found.class,
                _ => return current,
            }
        }
    }

    fn builtin_call(
        &self,
        callee: &Expr,
        method: BuiltinMethod,
        arguments: &[Expr],
    ) -> Result<String> {
        let ExprKind::Member {
            object, null_safe, ..
        } = &callee.kind
        else {
            return Err(internal("builtin method without a receiver", callee.span));
        };
        let receiver = self.expression(object)?;
        let receiver_type = self.context.type_of(object)?.non_null();
        let argument = match (arguments.first(), builtin_parameter(method, &receiver_type)) {
            (Some(argument), Some(parameter)) => self.value_as(argument, &parameter)?,
            _ => String::new(),
        };
        let value = if *null_safe {
            "value_"
        } else {
            receiver.as_str()
        };
        let code = builtin_code(method, &receiver_type, value, &argument);
        if !null_safe {
            return Ok(code);
        }
        // A `match`, not a closure: the argument may `await`.
        let result = if method == BuiltinMethod::Pop {
            code
        } else {
            format!("{SOME}({code})")
        };
        Ok(format!(
            "match {receiver} {{ {SOME}(value_) => {result}, {NONE} => {NONE} }}"
        ))
    }

    /// `Input.is_down(action)` reads the field `is_down` of the action's
    /// state; the same for `just_pressed` and `just_released`. Action names
    /// written as text are passed as they are: the game loop never allocates
    /// memory to ask for an action. `axis` and `vector` are functions of
    /// the runtime, as those of the mouse, and the pointer's methods read a
    /// field of the pointer's state.
    fn input_call(&self, callee: &Expr, method: &str, arguments: &[Expr]) -> Result<String> {
        if let Some(field) = pointer_field(method) {
            return Ok(format!("{RUNTIME}::input::pointer().{field}"));
        }
        match (method, arguments) {
            ("mouse_motion", []) => {
                return Ok(format!(
                    "{{ let [x_, y_] = {RUNTIME}::input::mouse_motion(); crate::classes::Vec2::new(x_, y_) }}"
                ));
            }
            ("is_mouse_captured", []) => {
                return Ok(format!("{RUNTIME}::input::is_mouse_captured()"));
            }
            ("capture_mouse", [captured]) => {
                let captured = self.value_as(captured, &Type::Bool)?;
                return Ok(format!("{RUNTIME}::input::capture_mouse({captured})"));
            }
            _ => {}
        }
        match arguments {
            [left, right, up, down] => {
                let actions = [left, right, up, down]
                    .map(|action| self.action_name(action))
                    .into_iter()
                    .collect::<Result<Vec<_>>>()?;
                Ok(format!(
                    "{{ let [x_, y_] = {RUNTIME}::input::vector({}); crate::classes::Vec2::new(x_, y_) }}",
                    actions.join(", ")
                ))
            }
            [negative, positive] => Ok(format!(
                "{RUNTIME}::input::axis({}, {})",
                self.action_name(negative)?,
                self.action_name(positive)?
            )),
            [action] => Ok(format!(
                "{RUNTIME}::input::action_state({}).{method}",
                self.action_name(action)?
            )),
            _ => Err(internal(
                "`Input` takes one, two or four actions",
                callee.span,
            )),
        }
    }

    /// An action name for the runtime: text as it is, or a borrowed value.
    fn action_name(&self, argument: &Expr) -> Result<String> {
        Ok(match &argument.kind {
            ExprKind::Literal(Literal::String(text)) => format!("{text:?}"),
            _ => format!("&({})", self.value_as(argument, &Type::String)?),
        })
    }
}

/// `(a, b,)`: a tuple of any length, one included.
fn tuple(items: &[String]) -> String {
    if items.is_empty() {
        "()".to_owned()
    } else {
        format!("({},)", items.join(", "))
    }
}

/// `receiver, arguments…`
fn with_receiver(receiver: String, arguments: &str) -> String {
    if arguments.is_empty() {
        receiver
    } else {
        format!("{receiver}, {arguments}")
    }
}

/// Methods of the classes implemented by the engine.
fn native_call(class: &str, method: &str, arguments: &str) -> Option<String> {
    match (class, method) {
        ("Debug", "print") => Some(format!("{RUNTIME}::print(&({arguments}))")),
        ("Debug", "show_fps") => Some(format!("{RUNTIME}::fps::show_fps({arguments})")),
        ("Scene", "load" | "find_by_name" | "find_by_tag" | "camera" | "camera_3d") => {
            Some(format!("crate::classes::Scene::{method}({arguments})"))
        }
        ("Sound", "load") => Some(format!("crate::classes::Sound::load({arguments})")),
        ("Body", "circle" | "rectangle" | "capsule" | "sphere" | "mesh") => {
            Some(format!("crate::classes::Body::{method}({arguments})"))
        }
        // `box` is a reserved word of Rust.
        ("Body", "box") => Some(format!("crate::classes::Body::box_({arguments})")),
        ("Audio", "volume") => Some(format!("{RUNTIME}::audio::volume()")),
        ("Audio", "set_volume") => Some(format!("{RUNTIME}::audio::set_volume({arguments})")),
        ("Audio", "group_volume") => Some(format!("{RUNTIME}::audio::group_volume({arguments})")),
        ("Audio", "set_group_volume") => {
            Some(format!("{RUNTIME}::audio::set_group_volume({arguments})"))
        }
        ("Time", "wait") => Some(format!("{RUNTIME}::tasks::wait({arguments})")),
        ("Time", "now") => Some(format!("{RUNTIME}::tasks::now()")),
        ("Time", "delta") => Some(format!("{RUNTIME}::tasks::delta()")),
        ("Time", "next_frame") => Some(format!("{RUNTIME}::tasks::next_frame()")),
        _ => None,
    }
}

/// The field of the runtime's pointer state that the `Input` method
/// `method` reads, if it is one of the pointer's.
fn pointer_field(method: &str) -> Option<&'static str> {
    match method {
        "pointer_x" => Some("x"),
        "pointer_y" => Some("y"),
        "has_pointer" => Some("is_present"),
        _ => None,
    }
}

/// The type of the argument of a builtin method, if it takes one.
fn builtin_parameter(method: BuiltinMethod, receiver: &Type) -> Option<Type> {
    match (method, receiver) {
        (BuiltinMethod::Min | BuiltinMethod::Max | BuiltinMethod::Atan2, _) => {
            Some(receiver.clone())
        }
        (BuiltinMethod::Contains | BuiltinMethod::Push, Type::List(element)) => {
            Some((**element).clone())
        }
        (BuiltinMethod::Contains, Type::String) => Some(Type::String),
        _ => None,
    }
}

/// A builtin method of `receiver` (a value of `receiver_type`).
fn builtin_code(
    method: BuiltinMethod,
    receiver_type: &Type,
    receiver: &str,
    argument: &str,
) -> String {
    use BuiltinMethod as Method;

    match (method, receiver_type) {
        (Method::Abs, integer) if integer.is_integer() => format!("({receiver}).wrapping_abs()"),
        (Method::Abs, _) => format!("({receiver}).abs()"),
        (Method::Min, _) => format!("({receiver}).min({argument})"),
        (Method::Max, _) => format!("({receiver}).max({argument})"),
        (Method::Floor, _) => format!("({receiver}).floor()"),
        (Method::Ceil, _) => format!("({receiver}).ceil()"),
        (Method::Round, _) => format!("({receiver}).round()"),
        (Method::Sqrt, _) => format!("({receiver}).sqrt()"),
        (Method::Sin, _) => format!("({receiver}).sin()"),
        (Method::Cos, _) => format!("({receiver}).cos()"),
        (Method::Atan2, _) => format!("({receiver}).atan2({argument})"),
        (Method::ToString, Type::Float | Type::Double) => {
            format!("{RUNTIME}::float_to_string({receiver})")
        }
        (Method::ToString, Type::String) => receiver.to_owned(),
        (Method::ToString, _) => format!("({receiver}).to_string()"),
        (Method::Length, Type::String) => format!("{RUNTIME}::text_length(&({receiver}))"),
        (Method::Contains, Type::String) => format!("({receiver}).contains(({argument}).as_str())"),
        (Method::Contains, _) => format!("({receiver}).contains(&({argument}))"),
        (Method::ToUpper, _) => format!("({receiver}).to_uppercase()"),
        (Method::ToLower, _) => format!("({receiver}).to_lowercase()"),
        (Method::Length, _) => format!("({receiver}).length()"),
        (Method::IsEmpty, _) => format!("({receiver}).is_empty()"),
        (Method::Push, _) => format!("({receiver}).push({argument})"),
        (Method::Pop, _) => format!("({receiver}).pop()"),
        (Method::Clear, _) => format!("({receiver}).clear()"),
    }
}
