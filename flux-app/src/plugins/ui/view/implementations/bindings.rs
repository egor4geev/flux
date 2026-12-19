use gpui::{App, KeyBinding, actions};

use crate::frame::notifications_panel::{FocusEditor, Hide};

actions!(
    plugin_view,
    [
        SelectNext,
        SelectPrevious,
        SelectFirst,
        SelectLast,
        SelectNextPage,
        SelectPreviousPage,
        /// →: expands the selected row, or goes to its first child.
        Expand,
        /// ←: collapses the selected row, or goes to its parent.
        Collapse,
        /// ↵: opens the selected row (`activated`).
        Activate,
        /// ↵ in a text field (`submitted`); ⌘↵ in a multi-line one.
        SubmitField,
        /// ↵ in a multi-line text field: a line break.
        NewLine,
        /// ⇥: the next text field of the view takes the keyboard (the first after the last).
        FocusNextField,
        /// ⇧⇥: the previous text field (the last before the first).
        FocusPreviousField,
        /// ⌘↵: the first primary button of the selected row (a card's "Take to Work"):
        /// `row-action`.
        RunRowAction,
        /// Esc in a text field (API 0.5): `cancelled` — the plugin closes the field's search bar.
        CancelField,
        /// ⌘F in a tool window or a tab (API 0.5): the plugin's own search (`find`).
        Find,
        /// ⌘G, ⇧⌘G: the next and the previous match of the plugin's search.
        FindNext,
        FindPrevious,
    ]
);

pub(in crate::plugins::ui::view) const CONTEXT: &str = "PluginView";

/// A text field of the view hands ↵ over to its element.
pub(in crate::plugins::ui::view) const FIELD_CONTEXT: &str = "PluginViewField";

/// A multi-line text field: ↵ is a line break, ⌘↵ submits.
pub(in crate::plugins::ui::view) const LINES_CONTEXT: &str = "PluginViewLines";

pub fn init(cx: &mut App) {
    crate::plugins::conversation::init(cx);
    let context = Some(CONTEXT);
    crate::base::keymap::bind_keys(
        cx,
        [
            KeyBinding::new("down", SelectNext, context),
            KeyBinding::new("up", SelectPrevious, context),
            KeyBinding::new("home", SelectFirst, context),
            KeyBinding::new("end", SelectLast, context),
            KeyBinding::new("pagedown", SelectNextPage, context),
            KeyBinding::new("pageup", SelectPreviousPage, context),
            KeyBinding::new("right", Expand, context),
            KeyBinding::new("left", Collapse, context),
            KeyBinding::new("enter", Activate, context),
            KeyBinding::new("cmd-enter", RunRowAction, context),
            // The plugin's search, not Flux's find in the editor (API 0.5).
            KeyBinding::new("cmd-f", Find, context),
            KeyBinding::new("cmd-g", FindNext, context),
            KeyBinding::new("cmd-shift-g", FindPrevious, context),
            KeyBinding::new("tab", FocusNextField, context),
            KeyBinding::new("shift-tab", FocusPreviousField, context),
            // The island on the right handles them for whichever window it shows.
            KeyBinding::new("escape", FocusEditor, context),
            KeyBinding::new("shift-escape", Hide, context),
        ],
    );
    crate::base::keymap::bind_keys(
        cx,
        [
            KeyBinding::new("enter", SubmitField, Some(FIELD_CONTEXT)),
            KeyBinding::new("escape", CancelField, Some(FIELD_CONTEXT)),
            KeyBinding::new("enter", NewLine, Some(LINES_CONTEXT)),
            KeyBinding::new("cmd-enter", SubmitField, Some(LINES_CONTEXT)),
        ],
    );
}
