//! What the debugger shows in a text: breakpoints before the line numbers, the line where the program
//! stands, and what its variables hold after the lines. What they stand for is up to who sets them
//! ([`Editor::set_breakpoints`]); a click comes back as [`BreakpointEvent::Clicked`]. All of it follows
//! the edits, each on its line.
//!
//! [`Editor::set_breakpoints`]: crate::Editor::set_breakpoints
//! [`BreakpointEvent::Clicked`]: crate::api::BreakpointEvent::Clicked

/// The structs, one per file.
mod structs {
    pub(super) mod debug_marks;
    pub(super) mod debug_paint;
    pub(super) mod value_pill;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    mod debug_marks;
    pub(super) mod debug_paint;
    mod drawing;
    pub(super) mod following;
    mod mouse;
    pub(super) mod signs;
    pub(super) mod slot;
    mod values;
}

pub(crate) use implementations::following::text_changed;
pub use implementations::signs::sign;
pub(in crate::ui) use implementations::slot::{scale, slot_width, stripe_room};
pub(in crate::ui) use structs::debug_marks::DebugMarks;
pub(in crate::ui) use structs::debug_paint::DebugPaint;

use structs::value_pill::ValuePill;
