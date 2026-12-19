//! What's New of a version found by the update check (part 10.8): a dialog with the release's
//! notes (Markdown of the release, drawn by [`crate::base::markdown`]), its date and channel, a link to
//! its page on GitHub, and Update and Restart (↵), Skip This Version, Later (Esc). While the update
//! downloads, the dialog shows its progress instead of the buttons.

/// The structs, one per file.
mod structs {
    pub(super) mod release_notes;
}
/// The code: the notes' view, opening them.
mod implementations {
    pub(super) mod notes_opening;
    mod release_notes;
}

pub use implementations::notes_opening::Confirm;
pub use implementations::notes_opening::Dismiss;
pub use implementations::notes_opening::init;
pub use implementations::notes_opening::open;
pub use structs::release_notes::ReleaseNotes;
