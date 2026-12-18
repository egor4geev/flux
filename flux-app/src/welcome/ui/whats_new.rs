//! What's New (part 10.7): after an update to a new minor version the guide's window shows, once,
//! what the version brought — a few cards, each with Try It, which runs the feature — and a link to
//! the release notes. The number of the version that ran last is kept in a file of its own
//! (`last-version` next to `settings.json`); a fresh install sees the guide, not this.
//!
//! The notes come with Flux: a small file per version in `assets/whats-new/`, in English and
//! Russian (data, not `tr` strings: a release writes them, not the code). Help → What's New shows
//! the notes of the running version — or of the latest version before it that has some — whenever
//! asked, seen or not.

/// The structs, one per file.
mod structs {
    pub(super) mod item;
    pub(super) mod notes;
    pub(super) mod text;
}
/// The code: the texts and the notes, reading the bundled notes, the record after an update, the
/// page.
mod implementations {
    pub(super) mod bundled_notes;
    pub(super) mod notes;
    pub(super) mod page;
    mod text;
    pub(super) mod update_record;
}

use implementations::bundled_notes::{all_notes, latest_up_to, notes_of_minor, parse_version};
use implementations::notes::RUNNING;
#[cfg(test)]
use implementations::page::date_label;
pub use implementations::page::render;
pub use implementations::update_record::after_update;
pub use structs::item::Item;
pub use structs::notes::Notes;
pub use structs::text::Text;
