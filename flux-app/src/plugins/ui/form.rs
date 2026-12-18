//! `dialogs.ask-form` (plugin API 0.3, part 10.3): a Flux dialog with several fields — a line of
//! text, several lines, a dropdown, checkboxes and notes between them — as the Open Task dialog of
//! JetBrains (the issue's state, a branch, the context) or a work log entry. A field can be enabled
//! by a checkbox (`enabled-by`); the plugin asks again with an `error` above the buttons when an
//! answer doesn't do. The answer goes back as `form-answered`: every field's value by its key (the
//! text, the chosen option's value, "true" / "false"), or none — cancelled. Forms wait for an open
//! modal as text questions do.
//!
//! The keyboard: Tab / ⇧Tab go from field to field (a disabled one is skipped), ↵ confirms (in a
//! field of several lines it starts a new line, and ⌘↵ confirms), Esc cancels, Space checks a
//! focused checkbox and opens a focused dropdown (↓ and ↑ too).
//!
//! A field of several lines is in the interface's font, growing with its text; with `code` — in
//! the code font, as the commit message (Flux's editor).
//!
//! Motion (ADR-040): an answered form stays a moment ([`RE_ASK_GRACE`], the answer gone at once):
//! a plugin that finds a value wrong asks again at once, and the same dialog takes the new form in
//! place — the error slides in and the dialog grows to it — instead of closing and opening again.

/// The enums, one per file.
mod enums {
    pub(super) mod input;
}
/// The structs, one per file.
mod structs {
    pub(super) mod field;
    pub(super) mod form_dialog;
    pub(super) mod form_keys;
    pub(super) mod open_menu;
}
/// Methods, trait implementations and free functions.
mod implementations {
    pub(super) mod answers;
    pub(super) mod bindings;
    mod form_dialog;
    mod form_keys;
}

pub(crate) use crate::plugins::actions::ChooseOption;
use enums::input::Input;
use implementations::answers::{ANSWERED, RE_ASK_GRACE};
pub(crate) use implementations::answers::{ask_form, show_form};
use implementations::bindings::bind_keys;
pub(crate) use implementations::bindings::{
    Confirm, Dismiss, FocusNext, FocusPrevious, NewLine, OpenChoice, ToggleFocused,
};
use structs::field::Field;
pub use structs::form_dialog::FormDialog;
use structs::form_keys::FormKeys;
use structs::open_menu::OpenMenu;
