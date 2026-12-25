use gpui::{PromptLevel, SharedString};

use crate::icons::IconName;
use crate::ui::dialog::{DialogButton, DialogFile, DialogPoint};

/// A question or a message.
#[derive(Debug, Clone)]
pub struct Dialog {
    pub level: PromptLevel,
    /// The icon at the title, in the color of the level; the level's own without it.
    pub icon: Option<IconName>,
    pub title: SharedString,
    /// Text under the title (wraps).
    pub message: Option<SharedString>,
    /// Long text in the code font with a scroll (git's output, a list of files).
    pub details: Option<SharedString>,
    /// The details wait behind a "Details" line instead of showing at once.
    pub folded: bool,
    /// The files the question is about, in a framed list: past a few they scroll.
    pub files: Vec<DialogFile>,
    /// Lines with an icon under the message (a plugin's permissions).
    pub points: Vec<DialogPoint>,
    /// The answer is an index into this list. They are shown as in macOS and JetBrains IDEs: the
    /// main button on the right, Cancel next to it, a destructive alternative of a dialog with a
    /// main button ("Don't Save") on the left.
    pub buttons: Vec<DialogButton>,
    /// Shows the "Don't ask again" checkbox; its state comes back in [`DialogAnswer`](crate::ui::dialog::structs::dialog_answer::DialogAnswer).
    pub dont_ask_again: bool,
}
