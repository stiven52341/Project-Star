//! When the game holds the mouse's cursor: only while its window has the
//! focus, so the player can always leave for another one.

/// Whether the cursor is captured, and when to capture or free it.
#[derive(Debug, Default)]
pub(crate) struct CursorCapture {
    is_focused: bool,
    is_captured: bool,
}

impl CursorCapture {
    /// The window took the focus, or lost it.
    pub(crate) const fn focus_changed(&mut self, is_focused: bool) {
        self.is_focused = is_focused;
    }

    /// Whether the window has the focus.
    pub(crate) const fn is_focused(&self) -> bool {
        self.is_focused
    }

    /// Whether to capture the cursor (`true`) or free it (`false`) now that
    /// the game `wishes` it captured or not; `None` if nothing changes. It
    /// counts as done: one that fails is tried again with the next focus.
    pub(crate) fn change(&mut self, wishes: bool) -> Option<bool> {
        let captured = wishes && self.is_focused;
        (captured != self.is_captured).then(|| {
            self.is_captured = captured;
            captured
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cursor_is_captured_once_when_the_game_wishes_it() {
        let mut cursor = CursorCapture::default();
        cursor.focus_changed(true);

        assert_eq!(cursor.change(false), None);
        assert_eq!(cursor.change(true), Some(true));
        assert_eq!(cursor.change(true), None);
        assert_eq!(cursor.change(false), Some(false));
    }

    #[test]
    fn it_is_free_while_another_window_has_the_focus() {
        let mut cursor = CursorCapture::default();
        assert_eq!(cursor.change(true), None);

        cursor.focus_changed(true);
        assert_eq!(cursor.change(true), Some(true));

        cursor.focus_changed(false);
        assert_eq!(cursor.change(true), Some(false));

        cursor.focus_changed(true);
        assert_eq!(cursor.change(true), Some(true));
    }
}
