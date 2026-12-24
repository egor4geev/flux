use gpui::SharedString;

use crate::ui::composer::MenuEntry;

/// A row of a picker's menu.
pub(in crate::ui::composer) enum MenuRow {
    Heading(SharedString),
    Entry(MenuEntry),
    Separator,
    /// A quiet line that explains the menu.
    Note(SharedString),
}
