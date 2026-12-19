//! The events of the prompt field (`base::prompt_input`), for its parent.

use std::path::PathBuf;

use gpui::Image;

/// Field events, for the parent.
#[derive(Debug, Clone, PartialEq)]
pub enum PromptInputEvent {
    /// The text changed: typing, paste, deletion, undo/redo, `set_text`.
    Changed,
    /// The caret or the selection moved (a list for the text at the caret follows it).
    SelectionChanged,
    /// ⌘V with a picture on the clipboard: the parent attaches it.
    ImagePasted(Image),
    /// ⌘V with files copied in Finder or Explorer, in a field that takes files
    /// ([`PromptInput::takes_files`]): the parent attaches them.
    ///
    /// [`PromptInput::takes_files`]: crate::base::prompt_input::PromptInput::takes_files
    FilesPasted(Vec<PathBuf>),
    /// ⌫ with the caret at the start and nothing selected: nothing to delete (the parent leaves a
    /// mode of the field — the shell mode of Claude's field, part 10.2).
    BackspaceAtStart,
    /// ↑ in the empty field: nowhere to go (the parent may take it — a plugin's conversation edits
    /// the user's last message, as the messengers do).
    UpWhenEmpty,
}
