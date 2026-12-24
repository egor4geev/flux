//! A small dialog with a text field ([`crate::sheet`]): the field under its label, a line that says what is
//! wrong with the text, optional checkboxes, Cancel and the main button (Rename…, New Tag…, Checkout Tag or
//! Revision…, Unstash as Branch…). Shown as an overlay window
//! (`Workspace::toggle_modal(window, cx, |window, cx| InputDialog::new(…)…)`); ↵ confirms when the
//! text is valid, Esc cancels.
//!
//! The owner says what is valid (`validate`, called on every change) and what to do with the text
//! and the checkboxes (`on_confirm`, called once; the dialog closes after it).

/// The structs, one per file.
mod structs {
    pub(super) mod input_dialog;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod dialog_keys;
    pub(super) mod input_dialog;
}

pub use implementations::dialog_keys::Confirm;
pub use implementations::dialog_keys::Dismiss;
pub use implementations::dialog_keys::init;
pub use structs::input_dialog::InputDialog;
