//! The engine's input, copied where StarScript's `Input` reads it.

use star_engine::star_input::Input;
use star_engine::star_platform::WindowSize;
use star_engine::star_render::{Camera, ScreenFit};
use star_script_runtime::input::{
    ActionState, is_mouse_captured, set_action_state, set_mouse_motion, set_pointer,
};

/// Copies where the player points, in world units, where `Input` reads it.
/// `view` is the camera the last frame was drawn from, on a `window`
/// adapted to it as `fit` says: what the player saw.
pub fn share_pointer(input: &Input, view: &Camera, window: WindowSize, fit: ScreenFit) {
    let position = input
        .pointer()
        .and_then(|pixel| view.fitted_screen_to_world_2d(pixel, window, fit));
    set_pointer(position.map(|point| (point.x, point.y)));
}

/// Copies how far the mouse moved, to the right and up, where `Input` reads
/// it.
pub fn share_mouse_motion(input: &Input) {
    let motion = input.mouse().motion();
    set_mouse_motion([motion.x, -motion.y]);
}

/// Captures the cursor, or lets it go, as the game's scripts last asked.
pub fn apply_mouse_capture(input: &mut Input) {
    input.mouse_mut().set_captured(is_mouse_captured());
}

/// Copies the state of each action, in the order of `names` (the order
/// they were declared to the runtime), where `Input` reads it.
pub fn share_actions<Name: AsRef<str>>(input: &Input, names: &[Name]) {
    let actions = input.actions();
    for (index, name) in names.iter().enumerate() {
        let name = name.as_ref();
        let state = ActionState {
            is_down: actions.is_down(name),
            just_pressed: actions.just_pressed(name),
            just_released: actions.just_released(name),
            strength: input.action_strength(name),
        };
        set_action_state(index, state);
    }
}

#[cfg(test)]
mod tests {
    use star_engine::star_platform::InputEvent;
    use star_engine::star_render::FitMode;
    use star_script_runtime::input::{
        action_state, capture_mouse, declare_actions, mouse_motion, pointer,
    };

    use super::*;

    #[test]
    fn actions_not_pressed_are_shared_as_up() {
        declare_actions(&["jump"]);
        set_action_state(
            0,
            ActionState {
                is_down: true,
                just_pressed: true,
                just_released: false,
                strength: 1.0,
            },
        );

        share_actions(&Input::new(), &["jump"]);

        let jump = action_state("jump");
        assert!(!jump.is_down);
        assert!(!jump.just_pressed);
        assert!(jump.strength.abs() < f32::EPSILON);
    }

    #[test]
    fn the_mouse_moves_up_as_the_world_does() {
        let mut input = Input::new();
        input.apply(InputEvent::MouseMotion { x: 3.0, y: 2.0 });

        share_mouse_motion(&input);

        assert_eq!(mouse_motion(), [3.0, -2.0]);
    }

    #[test]
    fn scripts_capture_the_mouse_and_let_it_go() {
        let mut input = Input::new();
        for captured in [true, false] {
            capture_mouse(captured);
            apply_mouse_capture(&mut input);
            assert_eq!(input.mouse().is_captured(), captured);
        }
    }

    #[test]
    fn no_pointer_is_shared_as_absent() {
        share_pointer(
            &Input::new(),
            &Camera::default(),
            WindowSize::new(800, 600),
            ScreenFit::default(),
        );

        assert!(!pointer().is_present);
    }

    #[test]
    fn the_pointer_is_found_on_the_view_as_the_window_shows_it() {
        let mut input = Input::new();
        input.apply(InputEvent::CursorMoved { x: 200.0, y: 0.0 });
        let window = WindowSize::new(400, 300);
        let wide_game = ScreenFit::new(FitMode::KeepWidth, (16, 9));

        share_pointer(&input, &Camera::new_2d(9.0), window, ScreenFit::default());
        let kept_height = pointer();
        share_pointer(&input, &Camera::new_2d(9.0), window, wide_game);
        let kept_width = pointer();

        assert!((kept_height.y - 4.5).abs() < 1e-5);
        assert!((kept_width.y - 6.0).abs() < 1e-5);
    }
}
