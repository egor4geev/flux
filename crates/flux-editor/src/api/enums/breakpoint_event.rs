//! What happens to the breakpoints of an editor, for who sets them: apart from [`EditorEvent`],
//! as no one else needs it.
//!
//! [`EditorEvent`]: crate::api::EditorEvent

use gpui::{Bounds, Pixels};

/// The breakpoints' place in the gutter; lines are counted from 0.
#[derive(Debug, Clone, PartialEq)]
pub enum BreakpointEvent {
    /// The place by a line was clicked; `alt` — with ⌥.
    Clicked { line: usize, alt: bool },
    /// The right button there: `bounds` — where the breakpoint is, or would be.
    Menu { line: usize, bounds: Bounds<Pixels> },
    /// An edit moved breakpoints, or took them away with their lines ([`Editor::breakpoints`] — the
    /// ones left), or did so to the watched line ([`Editor::watched_line`]).
    ///
    /// [`Editor::breakpoints`]: crate::Editor::breakpoints
    /// [`Editor::watched_line`]: crate::Editor::watched_line
    Moved,
}
