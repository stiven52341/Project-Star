//! What the editor's “Undo” and “Redo” (and their keys) act on: the
//! document shown, if it keeps steps to undo (the scene, and an image's
//! tab while it paints).

/// A document whose changes are undone and redone a step at a time.
pub(crate) trait Undoable {
    /// Whether there is a change to undo.
    fn can_undo(&self) -> bool;

    /// Whether there is a change undone to redo.
    fn can_redo(&self) -> bool;

    /// Takes the document back to how it was before the last change.
    fn undo(&mut self);

    /// Makes again the last change undone.
    fn redo(&mut self);
}
