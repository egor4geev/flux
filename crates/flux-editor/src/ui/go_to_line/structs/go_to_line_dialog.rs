use gpui::{Entity, SharedString, Subscription};

use crate::Editor;
use flux_base::input::TextInput;

pub struct GoToLine {
    pub(in crate::ui::go_to_line) editor: Entity<Editor>,
    pub(in crate::ui::go_to_line) input: Entity<TextInput>,
    /// Line count of the document and the cursor line (one-based), for the hint.
    pub(in crate::ui::go_to_line) line_count: usize,
    pub(in crate::ui::go_to_line) current_line: usize,
    /// The input could not be parsed, or the line is outside the document.
    pub(in crate::ui::go_to_line) error: Option<SharedString>,
    pub(in crate::ui::go_to_line) _subscription: Subscription,
}
