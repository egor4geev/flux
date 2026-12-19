use gpui::{Entity, SharedString, Subscription};

use crate::base::input::TextInput;
use crate::editor::Editor;

pub struct GoToLine {
    pub(in crate::editor::ui::go_to_line) editor: Entity<Editor>,
    pub(in crate::editor::ui::go_to_line) input: Entity<TextInput>,
    /// Line count of the document and the cursor line (one-based), for the hint.
    pub(in crate::editor::ui::go_to_line) line_count: usize,
    pub(in crate::editor::ui::go_to_line) current_line: usize,
    /// The input could not be parsed, or the line is outside the document.
    pub(in crate::editor::ui::go_to_line) error: Option<SharedString>,
    pub(in crate::editor::ui::go_to_line) _subscription: Subscription,
}
