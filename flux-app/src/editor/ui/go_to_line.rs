//! Go to line (cmd-l): "line" or "line:column", counting from one.
//!
//! A small popover with an input field. A line outside the document shows an error in the hint and
//! the window stays open; a column past the end of the line puts the cursor at the end of the line.

/// The structs, one per file.
mod structs {
    pub(super) mod go_to_line_dialog;
    pub(super) mod target;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod go_to_line_dialog;
    pub(super) mod go_to_line_keys;
    pub(super) mod line_targets;
}

pub use implementations::go_to_line_keys::Confirm;
pub use implementations::go_to_line_keys::Dismiss;
pub use implementations::go_to_line_keys::Toggle;
pub use implementations::go_to_line_keys::init;
pub use implementations::go_to_line_keys::toggle;
pub use structs::go_to_line_dialog::GoToLine;

use implementations::line_targets::parse_target;
use structs::target::Target;
