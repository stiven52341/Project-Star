//! The state of the game's input, as StarScript's `Input` class sees it: its
//! actions, where the player points and how the mouse moves.
//!
//! `Input.is_down("jump")` is a static call: it has no object to read the
//! engine's input from. So the generated game copies the state of every
//! action, and the pointer, here at the start of each frame, and the calls
//! read it back. The game runs on one thread, so the state is kept per thread.

use std::cell::{Cell, RefCell};

/// The state of one action during the current frame.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ActionState {
    /// Whether the action is held.
    pub is_down: bool,
    /// Whether the action went down during the current frame.
    pub just_pressed: bool,
    /// Whether the action went up during the current frame.
    pub just_released: bool,
    /// How strongly it is held, from `0.0` to `1.0`: a stick that leans a
    /// little gives a little.
    pub strength: f32,
}

/// Where the player points, in world units.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct PointerState {
    /// Horizontal position.
    pub x: f32,
    /// Vertical position, up.
    pub y: f32,
    /// Whether the player points somewhere this frame; if not, `x` and `y`
    /// are where they last did (the origin if they never did).
    pub is_present: bool,
}

struct Action {
    /// Its own copy of the name: an interpreted game reads its actions
    /// when it starts, so they are not part of the program.
    name: Box<str>,
    state: ActionState,
}

thread_local! {
    static ACTIONS: RefCell<Vec<Action>> = const { RefCell::new(Vec::new()) };
    static POINTER: Cell<PointerState> = const {
        Cell::new(PointerState { x: 0.0, y: 0.0, is_present: false })
    };
    static MOUSE_MOTION: Cell<[f32; 2]> = const { Cell::new([0.0, 0.0]) };
    static MOUSE_CAPTURED: Cell<bool> = const { Cell::new(false) };
}

/// Sets the actions of the game, all released. Called once, when it starts.
pub fn declare_actions(names: &[&str]) {
    ACTIONS.with(|actions| {
        if let Ok(mut actions) = actions.try_borrow_mut() {
            *actions = names
                .iter()
                .map(|name| Action {
                    name: Box::from(*name),
                    state: ActionState::default(),
                })
                .collect();
        }
    });
}

/// Sets the state of the action at `index` in the declared list. Called by
/// the game every frame; it never allocates memory.
pub fn set_action_state(index: usize, state: ActionState) {
    ACTIONS.with(|actions| {
        if let Ok(mut actions) = actions.try_borrow_mut()
            && let Some(action) = actions.get_mut(index)
        {
            action.state = state;
        }
    });
}

/// The state of the action `name`; an action that was not declared is never held.
#[must_use]
pub fn action_state(name: &str) -> ActionState {
    ACTIONS.with(|actions| {
        actions
            .try_borrow()
            .ok()
            .and_then(|actions| {
                actions
                    .iter()
                    .find(|action| &*action.name == name)
                    .map(|action| action.state)
            })
            .unwrap_or_default()
    })
}

/// The strength of the action `positive` minus that of `negative`: from
/// `-1.0` to `1.0`, for movements with two opposite actions.
#[must_use]
pub fn axis(negative: &str, positive: &str) -> f32 {
    action_state(positive).strength - action_state(negative).strength
}

/// `Input.vector(left, right, up, down)`: `[x, y]` from the four actions,
/// with `+y` up as in the world, for moving in every direction. It is
/// never longer than 1, so moving diagonally is not faster.
#[must_use]
pub fn vector(left: &str, right: &str, up: &str, down: &str) -> [f32; 2] {
    let [x, y] = [axis(left, right), axis(down, up)];
    let length = x.hypot(y);
    if length > 1.0 {
        [x / length, y / length]
    } else {
        [x, y]
    }
}

/// Sets where the player points this frame, as `(x, y)` in world units, or
/// `None` if they point nowhere: then the last position is kept.
pub fn set_pointer(position: Option<(f32, f32)>) {
    POINTER.with(|pointer| {
        let last = pointer.get();
        pointer.set(match position {
            Some((x, y)) => PointerState {
                x,
                y,
                is_present: true,
            },
            None => PointerState {
                is_present: false,
                ..last
            },
        });
    });
}

/// Where the player points this frame.
#[must_use]
pub fn pointer() -> PointerState {
    POINTER.with(Cell::get)
}

/// Sets how far the mouse moved this frame, to the right and up.
pub fn set_mouse_motion(motion: [f32; 2]) {
    MOUSE_MOTION.with(|mouse| mouse.set(motion));
}

/// `Input.mouse_motion()`: how far the mouse moved this frame, to the right
/// and up, in about pixels.
#[must_use]
pub fn mouse_motion() -> [f32; 2] {
    MOUSE_MOTION.with(Cell::get)
}

/// `Input.capture_mouse(captured)`: asks for the cursor to be hidden and
/// kept in the game's window, or let go. The game's loop passes it on at
/// the end of the frame; console programs have no window to keep it in.
pub fn capture_mouse(captured: bool) {
    MOUSE_CAPTURED.with(|mouse| mouse.set(captured));
}

/// `Input.is_mouse_captured()`: what the game last asked for.
#[must_use]
pub fn is_mouse_captured() -> bool {
    MOUSE_CAPTURED.with(Cell::get)
}

#[cfg(test)]
mod tests {
    use super::*;

    const HELD: ActionState = ActionState {
        is_down: true,
        just_pressed: true,
        just_released: false,
        strength: 1.0,
    };

    #[test]
    fn vectors_point_up_and_are_never_longer_than_one() {
        declare_actions(&["left", "right", "up", "down"]);
        set_action_state(2, HELD);

        assert_eq!(vector("left", "right", "up", "down"), [0.0, 1.0]);

        set_action_state(1, HELD);
        let [x, y] = vector("left", "right", "up", "down");
        assert!((x.hypot(y) - 1.0).abs() < 1e-6 && (x - y).abs() < 1e-6);

        let half = ActionState {
            strength: 0.5,
            ..HELD
        };
        set_action_state(1, half);
        set_action_state(2, ActionState::default());
        assert_eq!(vector("left", "right", "up", "down"), [0.5, 0.0]);
    }

    #[test]
    fn declared_actions_start_released() {
        declare_actions(&["jump"]);

        assert_eq!(action_state("jump"), ActionState::default());
    }

    #[test]
    fn states_are_read_back_by_name() {
        declare_actions(&["jump", "fire"]);

        set_action_state(1, HELD);

        assert_eq!(action_state("fire"), HELD);
        assert_eq!(action_state("jump"), ActionState::default());
    }

    #[test]
    fn unknown_actions_and_indexes_are_ignored() {
        declare_actions(&["jump"]);

        set_action_state(5, HELD);

        assert_eq!(action_state("dance"), ActionState::default());
    }

    #[test]
    fn declaring_again_replaces_the_actions() {
        declare_actions(&["jump"]);
        set_action_state(0, HELD);

        declare_actions(&["fire"]);

        assert_eq!(action_state("jump"), ActionState::default());
    }

    #[test]
    fn axes_subtract_the_negative_action() {
        declare_actions(&["left", "right"]);
        let leaning = ActionState {
            strength: 0.25,
            ..ActionState::default()
        };

        set_action_state(0, leaning);

        assert!((axis("left", "right") + 0.25).abs() < f32::EPSILON);

        set_action_state(1, HELD);

        assert!((axis("left", "right") - 0.75).abs() < f32::EPSILON);
    }

    #[test]
    fn the_mouse_is_read_back() {
        assert_eq!(mouse_motion(), [0.0, 0.0]);
        assert!(!is_mouse_captured());

        set_mouse_motion([3.0, -1.0]);
        capture_mouse(true);

        assert_eq!(mouse_motion(), [3.0, -1.0]);
        assert!(is_mouse_captured());
    }

    #[test]
    fn the_pointer_is_read_back() {
        set_pointer(Some((1.5, -2.0)));

        assert_eq!(
            pointer(),
            PointerState {
                x: 1.5,
                y: -2.0,
                is_present: true
            }
        );
    }

    #[test]
    fn a_missing_pointer_keeps_its_last_position() {
        set_pointer(Some((1.5, -2.0)));

        set_pointer(None);

        assert_eq!(
            pointer(),
            PointerState {
                x: 1.5,
                y: -2.0,
                is_present: false
            }
        );
    }
}
