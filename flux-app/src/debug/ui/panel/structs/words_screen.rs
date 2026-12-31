use gpui::Entity;

use crate::terminal::TerminalView;

/// The debugger's words about a failure on a screen of their own, to select and copy.
pub(in crate::debug::ui::panel) struct WordsScreen {
    pub(in crate::debug::ui::panel) words: String,
    pub(in crate::debug::ui::panel) screen: Entity<TerminalView>,
    /// The size of the screen, in letters.
    pub(in crate::debug::ui::panel) columns: usize,
    pub(in crate::debug::ui::panel) rows: usize,
}
