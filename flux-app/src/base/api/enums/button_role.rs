//! What a dialog's button does to its look and keys (`base::dialog`).

/// What a button does to the dialog's look and keys.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonRole {
    /// The default answer: accent background, ↵.
    Primary,
    Normal,
    /// Destroys something (Force Push, Delete, Don't Save): red text; never the default.
    Danger,
    /// Backs out: Esc, closing the dialog.
    Cancel,
}
