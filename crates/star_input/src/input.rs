//! State of every input device, updated from the platform's input events.

use star_math::Vec2;
use star_platform::{ButtonState, GamepadButton, InputEvent, TouchPhase};

use crate::action_map::ActionMap;
use crate::actions::Actions;
use crate::binding::Binding;
use crate::gamepads::Gamepads;
use crate::keyboard::Keyboard;
use crate::mouse::Mouse;
use crate::stick_direction::StickDirection;
use crate::touches::{Touch, Touches};

/// Everything the player is doing with their input devices this frame.
///
/// Games normally ask for [`Input::actions`], which work with any device;
/// each device is also available for what is specific to it.
///
/// The engine feeds it with [`Input::apply`] as events arrive and calls
/// [`Input::end_frame`] after each update; games only read it.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Input {
    keyboard: Keyboard,
    mouse: Mouse,
    touches: Touches,
    gamepads: Gamepads,
    actions: Actions,
}

impl Input {
    /// Input without actions, with no key or button held.
    #[must_use]
    pub fn new() -> Self {
        Self::with_actions(ActionMap::new())
    }

    /// Input that tracks the actions of `map`.
    #[must_use]
    pub fn with_actions(map: ActionMap) -> Self {
        Self {
            keyboard: Keyboard::new(),
            mouse: Mouse::new(),
            touches: Touches::new(),
            gamepads: Gamepads::new(),
            actions: Actions::new(map),
        }
    }

    /// State of the game's actions.
    #[must_use]
    pub const fn actions(&self) -> &Actions {
        &self.actions
    }

    /// State of the keyboard.
    #[must_use]
    pub const fn keyboard(&self) -> &Keyboard {
        &self.keyboard
    }

    /// State of the mouse.
    #[must_use]
    pub const fn mouse(&self) -> &Mouse {
        &self.mouse
    }

    /// The mouse, to capture its cursor or let it go.
    pub const fn mouse_mut(&mut self) -> &mut Mouse {
        &mut self.mouse
    }

    /// Fingers on the touch screen.
    #[must_use]
    pub const fn touches(&self) -> &Touches {
        &self.touches
    }

    /// Connected gamepads.
    #[must_use]
    pub const fn gamepads(&self) -> &Gamepads {
        &self.gamepads
    }

    /// Where the player points, in physical pixels from the window's top-left
    /// corner (Y grows downwards): a finger on the screen (the first one
    /// listed in [`Touches`]), or one that left it during this frame, wins
    /// over the mouse cursor. `None` with no finger and the cursor outside
    /// the window or captured.
    #[must_use]
    pub fn pointer(&self) -> Option<Vec2> {
        self.touches
            .iter()
            .next()
            .map(Touch::position)
            .or_else(|| self.mouse.position())
    }

    /// Updates the state with something the user did.
    pub fn apply(&mut self, event: InputEvent) {
        match event {
            InputEvent::Key { key, state } => {
                if self.keyboard.set(key, state) {
                    self.actions.binding_changed(Binding::Key(key), state);
                }
            }
            InputEvent::MouseButton { button, state } => {
                if self.mouse.set_button(button, state) {
                    self.actions
                        .binding_changed(Binding::MouseButton(button), state);
                }
            }
            InputEvent::CursorMoved { x, y } => self.mouse.move_cursor(Vec2::new(x, y)),
            InputEvent::CursorLeft => self.mouse.leave_window(),
            InputEvent::MouseMotion { x, y } => self.mouse.move_by(Vec2::new(x, y)),
            InputEvent::MouseWheel { x, y } => self.mouse.scroll(Vec2::new(x, y)),
            InputEvent::Touch { id, phase, x, y } => self.touch(id, phase, Vec2::new(x, y)),
            InputEvent::GamepadConnected { gamepad } => self.gamepads.connect(gamepad),
            InputEvent::GamepadDisconnected { gamepad } => {
                self.change_gamepads(|gamepads| gamepads.disconnect(gamepad));
            }
            InputEvent::GamepadButton {
                gamepad,
                button,
                state,
            } => self.change_gamepads(|gamepads| gamepads.set_button(gamepad, button, state)),
            InputEvent::GamepadAxis {
                gamepad,
                axis,
                value,
            } => self.change_gamepads(|gamepads| gamepads.set_axis(gamepad, axis, value)),
            InputEvent::FocusLost => self.release_everything(),
        }
    }

    /// Ends the current frame: forgets what was just pressed, released or
    /// scrolled, and keeps what is still held.
    pub fn end_frame(&mut self) {
        self.keyboard.end_frame();
        self.mouse.end_frame();
        self.touches.end_frame();
        self.gamepads.end_frame();
        self.actions.end_frame();
    }

    /// The [`Binding::Touch`] actions follow whether any finger is down.
    fn touch(&mut self, id: u64, phase: TouchPhase, position: Vec2) {
        let was_touching = self.touches.is_any_down();
        self.touches.apply(id, phase, position);
        let is_touching = self.touches.is_any_down();
        self.follow_binding(Binding::Touch, was_touching, is_touching);
    }

    /// The [`Binding::GamepadButton`] and [`Binding::GamepadStick`] actions
    /// follow whether the button is held, or the stick leans that way, on
    /// any gamepad; disconnecting one can release several at once.
    fn change_gamepads(&mut self, change: impl FnOnce(&mut Gamepads)) {
        let buttons_before = self.gamepads.held_buttons();
        let directions_before = self.gamepads.held_directions();
        change(&mut self.gamepads);
        let buttons_after = self.gamepads.held_buttons();
        let directions_after = self.gamepads.held_directions();
        for (index, button) in GamepadButton::ALL.iter().enumerate() {
            self.follow_binding(
                Binding::GamepadButton(*button),
                buttons_before[index],
                buttons_after[index],
            );
        }
        for (index, direction) in StickDirection::ALL.iter().enumerate() {
            self.follow_binding(
                Binding::GamepadStick(*direction),
                directions_before[index],
                directions_after[index],
            );
        }
    }

    /// How strongly the action `name` is held, from `0.0` to `1.0`: the
    /// strongest of its bindings. Keys, mouse buttons, touch and gamepad
    /// buttons give `1.0` while held; triggers give how far they are
    /// pressed, and stick directions how far the stick leans that way, so a
    /// stick can give some strength before it holds the action. An action
    /// that does not exist gives `0.0`.
    #[must_use]
    pub fn action_strength(&self, name: &str) -> f32 {
        self.actions
            .bindings(name)
            .unwrap_or_default()
            .iter()
            .map(|binding| self.binding_strength(*binding))
            .fold(0.0, f32::max)
    }

    fn binding_strength(&self, binding: Binding) -> f32 {
        let held = |is_down: bool| if is_down { 1.0 } else { 0.0 };
        match binding {
            Binding::Key(key) => held(self.keyboard.is_down(key)),
            Binding::MouseButton(button) => held(self.mouse.is_down(button)),
            Binding::Touch => held(self.touches.is_any_down()),
            Binding::GamepadButton(button) => self.gamepads.button_strength(button),
            Binding::GamepadStick(direction) => self.gamepads.stick_strength(direction),
        }
    }

    /// Tells the actions about `binding` if it went from held to released or back.
    fn follow_binding(&mut self, binding: Binding, was_down: bool, is_down: bool) {
        let state = match (was_down, is_down) {
            (false, true) => ButtonState::Pressed,
            (true, false) => ButtonState::Released,
            _ => return,
        };
        self.actions.binding_changed(binding, state);
    }

    fn release_everything(&mut self) {
        self.keyboard.release_all();
        self.mouse.release_all();
        self.touches.release_all();
        self.actions.release_all();
    }
}

#[cfg(test)]
mod tests {
    use star_platform::{GamepadAxis, Key, MouseButton};

    use super::*;

    fn press(key: Key) -> InputEvent {
        InputEvent::Key {
            key,
            state: ButtonState::Pressed,
        }
    }

    #[test]
    fn key_events_reach_the_keyboard() {
        let mut input = Input::new();

        input.apply(press(Key::A));

        assert!(input.keyboard().just_pressed(Key::A));
    }

    #[test]
    fn mouse_events_reach_the_mouse() {
        let mut input = Input::new();

        input.apply(InputEvent::MouseButton {
            button: MouseButton::Left,
            state: ButtonState::Pressed,
        });
        input.apply(InputEvent::CursorMoved { x: 3.0, y: 4.0 });
        input.apply(InputEvent::MouseWheel { x: 0.0, y: -1.0 });
        input.apply(InputEvent::MouseMotion { x: 2.0, y: 1.0 });

        assert!(input.mouse().is_down(MouseButton::Left));
        assert_eq!(input.mouse().position(), Some(Vec2::new(3.0, 4.0)));
        assert_eq!(input.mouse().wheel(), Vec2::new(0.0, -1.0));
        assert_eq!(input.mouse().motion(), Vec2::new(2.0, 1.0));

        input.apply(InputEvent::CursorLeft);

        assert_eq!(input.mouse().position(), None);
    }

    #[test]
    fn losing_focus_releases_every_key_and_button() {
        let mut input = Input::new();
        input.apply(press(Key::W));
        input.apply(InputEvent::MouseButton {
            button: MouseButton::Left,
            state: ButtonState::Pressed,
        });
        input.end_frame();

        input.apply(InputEvent::FocusLost);

        assert!(!input.keyboard().is_down(Key::W));
        assert!(input.keyboard().just_released(Key::W));
        assert!(!input.mouse().is_down(MouseButton::Left));
    }

    fn jump_input() -> Input {
        let mut map = ActionMap::new();
        map.add(JUMP, &[Key::Space.into(), MouseButton::Left.into()])
            .unwrap();
        Input::with_actions(map)
    }

    const JUMP: &str = "jump";

    #[test]
    fn keys_and_buttons_trigger_their_actions() {
        let mut input = jump_input();

        input.apply(InputEvent::MouseButton {
            button: MouseButton::Left,
            state: ButtonState::Pressed,
        });

        assert!(input.actions().just_pressed(JUMP));
    }

    #[test]
    fn repeated_press_events_do_not_count_twice_for_actions() {
        let mut input = jump_input();
        input.apply(press(Key::Space));
        input.apply(press(Key::Space));

        input.apply(InputEvent::Key {
            key: Key::Space,
            state: ButtonState::Released,
        });

        assert!(!input.actions().is_down(JUMP));
    }

    #[test]
    fn losing_focus_releases_every_action() {
        let mut input = jump_input();
        input.apply(press(Key::Space));

        input.apply(InputEvent::FocusLost);

        assert!(!input.actions().is_down(JUMP));
    }

    #[test]
    fn ending_the_frame_forgets_action_changes() {
        let mut input = jump_input();
        input.apply(press(Key::Space));

        input.end_frame();

        assert!(input.actions().is_down(JUMP));
        assert!(!input.actions().just_pressed(JUMP));
    }

    fn touch(id: u64, phase: TouchPhase) -> InputEvent {
        InputEvent::Touch {
            id,
            phase,
            x: 1.0,
            y: 2.0,
        }
    }

    fn tap_input() -> Input {
        let mut map = ActionMap::new();
        map.add(JUMP, &[Binding::Touch]).unwrap();
        Input::with_actions(map)
    }

    #[test]
    fn touch_events_reach_the_touches() {
        let mut input = Input::new();

        input.apply(touch(1, TouchPhase::Started));

        assert!(input.touches().is_any_down());
        assert_eq!(input.touches().iter().count(), 1);
    }

    #[test]
    fn touching_the_screen_triggers_touch_actions() {
        let mut input = tap_input();

        input.apply(touch(1, TouchPhase::Started));

        assert!(input.actions().just_pressed(JUMP));
    }

    #[test]
    fn touch_actions_stay_held_until_the_last_finger_leaves() {
        let mut input = tap_input();
        input.apply(touch(1, TouchPhase::Started));
        input.apply(touch(2, TouchPhase::Started));
        input.end_frame();

        input.apply(touch(1, TouchPhase::Ended));

        assert!(input.actions().is_down(JUMP));

        input.apply(touch(2, TouchPhase::Ended));

        assert!(input.actions().just_released(JUMP));
    }

    #[test]
    fn losing_focus_lifts_every_finger() {
        let mut input = tap_input();
        input.apply(touch(1, TouchPhase::Started));

        input.apply(InputEvent::FocusLost);

        assert!(!input.touches().is_any_down());
        assert!(!input.actions().is_down(JUMP));
    }

    fn gamepad_button(gamepad: usize, state: ButtonState) -> InputEvent {
        InputEvent::GamepadButton {
            gamepad,
            button: GamepadButton::South,
            state,
        }
    }

    fn gamepad_jump_input() -> Input {
        let mut map = ActionMap::new();
        map.add(JUMP, &[GamepadButton::South.into()]).unwrap();
        Input::with_actions(map)
    }

    #[test]
    fn gamepad_events_reach_the_gamepads() {
        let mut input = Input::new();

        input.apply(InputEvent::GamepadConnected { gamepad: 0 });
        input.apply(InputEvent::GamepadAxis {
            gamepad: 0,
            axis: star_platform::GamepadAxis::LeftStickX,
            value: -0.5,
        });

        let gamepad = input.gamepads().iter().next().unwrap();
        assert_eq!(gamepad.axis(star_platform::GamepadAxis::LeftStickX), -0.5);
    }

    #[test]
    fn gamepad_buttons_trigger_their_actions_on_any_gamepad() {
        let mut input = gamepad_jump_input();
        input.apply(gamepad_button(0, ButtonState::Pressed));
        input.apply(gamepad_button(1, ButtonState::Pressed));
        input.end_frame();

        input.apply(gamepad_button(0, ButtonState::Released));

        assert!(input.actions().is_down(JUMP), "the second gamepad holds it");

        input.apply(gamepad_button(1, ButtonState::Released));

        assert!(input.actions().just_released(JUMP));
    }

    #[test]
    fn disconnecting_a_gamepad_releases_its_actions() {
        let mut input = gamepad_jump_input();
        input.apply(gamepad_button(0, ButtonState::Pressed));

        input.apply(InputEvent::GamepadDisconnected { gamepad: 0 });

        assert!(!input.actions().is_down(JUMP));
        assert_eq!(input.gamepads().iter().count(), 0);
    }

    #[test]
    fn ending_the_frame_keeps_held_keys() {
        let mut input = Input::new();
        input.apply(press(Key::D));

        input.end_frame();

        assert!(input.keyboard().is_down(Key::D));
        assert!(!input.keyboard().just_pressed(Key::D));
    }

    #[test]
    fn the_pointer_is_the_mouse_cursor_without_fingers() {
        let mut input = Input::new();

        assert_eq!(input.pointer(), None);

        input.apply(InputEvent::CursorMoved { x: 3.0, y: 4.0 });

        assert_eq!(input.pointer(), Some(Vec2::new(3.0, 4.0)));
    }

    #[test]
    fn fingers_win_over_the_mouse_until_the_frame_they_leave_ends() {
        let mut input = Input::new();
        input.apply(InputEvent::CursorMoved { x: 3.0, y: 4.0 });
        input.apply(touch(1, TouchPhase::Started));

        assert_eq!(input.pointer(), Some(Vec2::new(1.0, 2.0)));

        input.apply(touch(1, TouchPhase::Ended));

        assert_eq!(input.pointer(), Some(Vec2::new(1.0, 2.0)));

        input.end_frame();

        assert_eq!(input.pointer(), Some(Vec2::new(3.0, 4.0)));
    }

    fn stick(value: f32) -> InputEvent {
        InputEvent::GamepadAxis {
            gamepad: 0,
            axis: GamepadAxis::LeftStickX,
            value,
        }
    }

    fn move_input() -> Input {
        let mut map = ActionMap::new();
        map.add(
            JUMP,
            &[Key::D.into(), StickDirection::LeftStickRight.into()],
        )
        .unwrap();
        Input::with_actions(map)
    }

    #[test]
    fn sticks_hold_actions_from_half_their_travel() {
        let mut input = move_input();

        input.apply(stick(0.3));

        assert!(!input.actions().is_down(JUMP));
        assert!((input.action_strength(JUMP) - 0.3).abs() < f32::EPSILON);

        input.apply(stick(0.8));

        assert!(input.actions().just_pressed(JUMP));
        assert!((input.action_strength(JUMP) - 0.8).abs() < f32::EPSILON);

        input.apply(stick(-0.8));

        assert!(input.actions().just_released(JUMP));
        assert!(input.action_strength(JUMP).abs() < f32::EPSILON);
    }

    #[test]
    fn the_strongest_binding_gives_the_strength() {
        let mut input = move_input();
        input.apply(stick(0.3));

        input.apply(press(Key::D));

        assert!((input.action_strength(JUMP) - 1.0).abs() < f32::EPSILON);
        assert!(input.action_strength("dance").abs() < f32::EPSILON);
    }

    #[test]
    fn triggers_give_how_far_they_are_pressed() {
        let mut map = ActionMap::new();
        map.add(JUMP, &[GamepadButton::RightTrigger.into()])
            .unwrap();
        let mut input = Input::with_actions(map);

        input.apply(InputEvent::GamepadAxis {
            gamepad: 0,
            axis: GamepadAxis::RightTrigger,
            value: 0.25,
        });

        assert!((input.action_strength(JUMP) - 0.25).abs() < f32::EPSILON);
    }

    #[test]
    fn disconnecting_a_leaning_gamepad_releases_its_directions() {
        let mut input = move_input();
        input.apply(stick(1.0));

        input.apply(InputEvent::GamepadDisconnected { gamepad: 0 });

        assert!(!input.actions().is_down(JUMP));
    }
}
