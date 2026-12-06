//! Runtime errors: what stops a game because it cannot continue correctly.

use std::cell::Cell;
use std::fmt;

thread_local! {
    /// Whether this thread runs `parallel` functions, whose faults stop the
    /// game from its own thread, when their result is awaited.
    static ON_WORKER: Cell<bool> = const { Cell::new(false) };
}

/// A fault on a thread of `parallel` functions, on its way to the game's
/// thread.
pub(crate) struct WorkerFault(pub(crate) String);

/// Marks the current thread as one that runs `parallel` functions.
pub(crate) fn mark_worker_thread() {
    ON_WORKER.with(|on_worker| on_worker.set(true));
}

/// A StarScript error found while running, such as dividing an integer by
/// zero, before it stops anything: the interpreter returns it, and the
/// generated Rust hands its message to [`fault`]. Both give the same text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimeError {
    message: String,
}

impl RuntimeError {
    /// An error explained by `message`, in StarScript terms.
    #[must_use]
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }

    /// What went wrong, without the prefix that [`fault`] adds.
    #[must_use]
    pub fn message(&self) -> &str {
        &self.message
    }

    /// Stops the game with this error (see [`fault`]).
    #[cold]
    #[track_caller]
    pub fn stop(&self) -> ! {
        fault(&self.message)
    }
}

impl fmt::Display for RuntimeError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{FAULT_PREFIX}{}", self.message)
    }
}

impl std::error::Error for RuntimeError {}

/// What every runtime error starts with, compiled or interpreted.
const FAULT_PREFIX: &str = "StarScript runtime error: ";

/// Stops the game with `message`, explained in StarScript terms.
///
/// This is the only place where the engine is allowed to panic (agreed
/// exception to the rule against `panic!`, see `CLAUDE.md`): the errors that
/// reach it, such as reading past the end of a list or dividing an integer by
/// zero, cannot be detected when compiling and leave no correct way to go on.
/// Stopping with a clear message is safer than continuing with a made-up value.
///
/// On a thread of `parallel` functions it only stops the work, silently,
/// so the game's thread reports it once, when it awaits the result.
///
/// # Panics
///
/// Always: that is how the game stops.
#[cold]
#[track_caller]
pub fn fault(message: &str) -> ! {
    if ON_WORKER.with(Cell::get) {
        // Unwinds without the panic message, which the game's thread gives.
        std::panic::resume_unwind(Box::new(WorkerFault(message.to_owned())));
    }
    #[allow(clippy::panic)]
    {
        panic!("{FAULT_PREFIX}{message}")
    }
}

/// The value of something the compiler proved is never `null` here.
///
/// The compiler only calls this after a check such as `if x != null`, so a
/// `None` would mean a bug in the compiler itself, not in the game.
#[track_caller]
pub fn proven<T>(value: Option<T>) -> T {
    match value {
        Some(value) => value,
        None => fault("internal compiler error: a value proven not to be null is null"),
    }
}

/// `value!`: the value, which the program says is not `null` here.
#[track_caller]
pub fn not_null<T>(value: Option<T>) -> T {
    try_not_null(value).unwrap_or_else(|error| error.stop())
}

/// [`not_null`] that returns its error instead of stopping the game.
///
/// # Errors
///
/// When `value` is `null`.
pub fn try_not_null<T>(value: Option<T>) -> Result<T, RuntimeError> {
    value.ok_or_else(|| RuntimeError::new("a value marked with `!` is `null`"))
}

/// A field or `var` read where a check (`!= null`, `is`) proved what it
/// is: the value, if it still is that (`Some`). A call between the check and
/// the read may have changed it; the game cannot go on as if it had not.
#[track_caller]
pub fn still_checked<T>(value: Option<T>, name: &str) -> T {
    try_still_checked(value, name).unwrap_or_else(|error| error.stop())
}

/// [`still_checked`] that returns its error instead of stopping the game.
///
/// # Errors
///
/// When `value` is no longer what the check proved (`None`).
pub fn try_still_checked<T>(value: Option<T>, name: &str) -> Result<T, RuntimeError> {
    value.ok_or_else(|| {
        RuntimeError::new(format!(
            "`{name}` changed after it was checked, so the check no longer holds"
        ))
    })
}

/// What `copy()` of an object of `class` gave, seen as `class` (`Some` if
/// it is one): a class may write its own `copy()`, which may give an object
/// of another class.
#[track_caller]
pub fn copy_of_class<T>(copy: Option<T>, class: &str) -> T {
    try_copy_of_class(copy, class).unwrap_or_else(|error| error.stop())
}

/// [`copy_of_class`] that returns its error instead of stopping the game.
///
/// # Errors
///
/// When the copy is not of `class` (`None`).
pub fn try_copy_of_class<T>(copy: Option<T>, class: &str) -> Result<T, RuntimeError> {
    copy.ok_or_else(|| {
        RuntimeError::new(format!(
            "`copy()` of a `{class}` gave an object that is not a `{class}`"
        ))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[should_panic(expected = "`copy()` of a `Boss` gave an object that is not a `Boss`")]
    fn copies_of_another_class_are_a_fault() {
        copy_of_class::<i32>(None, "Boss");
    }

    #[test]
    fn runtime_errors_read_as_faults() {
        let error = RuntimeError::new("boom");
        assert_eq!(error.message(), "boom");
        assert_eq!(error.to_string(), "StarScript runtime error: boom");
    }

    #[test]
    fn proven_values_are_returned() {
        assert_eq!(proven(Some(3)), 3);
    }

    #[test]
    #[should_panic(expected = "StarScript runtime error: internal compiler error")]
    fn proven_null_is_a_fault() {
        proven::<i64>(None);
    }

    #[test]
    fn not_null_values_are_returned() {
        assert_eq!(not_null(Some("hola")), "hola");
        assert_eq!(try_not_null(Some(3)), Ok(3));
    }

    #[test]
    fn not_null_returns_its_error() {
        let error = try_not_null::<i32>(None).map_err(|error| error.message().to_owned());
        assert_eq!(error, Err("a value marked with `!` is `null`".to_owned()));
    }

    #[test]
    #[should_panic(expected = "StarScript runtime error: a value marked with `!` is `null`")]
    fn not_null_of_null_is_a_fault() {
        not_null::<i32>(None);
    }

    #[test]
    fn checked_values_that_did_not_change_are_returned() {
        assert_eq!(still_checked(Some(4), "lives"), 4);
    }

    #[test]
    #[should_panic(expected = "`body` changed after it was checked, so the check no longer holds")]
    fn checked_values_that_changed_are_a_fault() {
        still_checked::<i32>(None, "body");
    }

    #[test]
    #[should_panic(expected = "StarScript runtime error: boom")]
    fn faults_explain_the_problem() {
        fault("boom");
    }
}
