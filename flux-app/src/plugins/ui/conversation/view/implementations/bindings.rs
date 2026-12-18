use gpui::{App, KeyBinding, actions};

actions!(
    plugin_conversation,
    [
        /// ↵ in the field: sends it (saves the edited message).
        Send,
        /// Esc in the field: leaves the editing of a message.
        CancelEdit,
        /// ⌘C: the selected part of a message's text.
        CopySelection,
        /// Esc: the selection goes (only then — otherwise Esc does what it did).
        ClearSelection,
        /// The field's formatting (API 0.5): the selection between Markdown marks.
        FormatBold,
        FormatItalic,
        FormatStrikethrough,
        FormatSpoiler,
        FormatMonospace,
        /// ⌘K: asks the address, then `[text](address)`.
        FormatLink,
        /// ⇧F10 in the field: its menu, from the keyboard.
        ShowFieldMenu,
        /// ⌘A while selecting messages (part 5): every loaded one.
        SelectAllMessages,
    ]
);

pub(in crate::plugins::ui::conversation::view) const CONTEXT: &str = "PluginConversation";

pub(in crate::plugins::ui::conversation::view) const FIELD_CONTEXT: &str =
    "PluginConversationField";

pub fn init(cx: &mut App) {
    let field = Some(FIELD_CONTEXT);
    crate::base::keymap::bind_keys(
        cx,
        [
            KeyBinding::new("enter", Send, field),
            KeyBinding::new("escape", CancelEdit, field),
            KeyBinding::new("cmd-c", CopySelection, Some(CONTEXT)),
            KeyBinding::new("escape", ClearSelection, Some(CONTEXT)),
            KeyBinding::new("cmd-a", SelectAllMessages, Some(CONTEXT)),
            // The field's formatting: in the field they win over the window's keys (⌘K Commit,
            // ⇧⌘P the palette); without formatting the action passes them on.
            KeyBinding::new("cmd-b", FormatBold, field),
            KeyBinding::new("cmd-i", FormatItalic, field),
            KeyBinding::new("cmd-shift-x", FormatStrikethrough, field),
            KeyBinding::new("cmd-shift-p", FormatSpoiler, field),
            KeyBinding::new("cmd-shift-m", FormatMonospace, field),
            KeyBinding::new("cmd-k", FormatLink, field),
            KeyBinding::new("shift-f10", ShowFieldMenu, field),
        ],
    );
}
