//! What's New (part 10.7): after an update to a new minor version the guide's window shows, once,
//! what a project should open with, and what the version brought — cards, each with Try It, which
//! leads to the feature — with a link to the release notes. What is chosen there is applied by its
//! button only: Later and Esc leave everything as it was. The number of the version that ran last is
//! kept in a file of its own (`last-version` next to `settings.json`); a fresh install sees the guide,
//! not this.
//!
//! The notes come with Flux: a small file per version in `assets/whats-new/`, in English and
//! Russian (data, not `tr` strings: a release writes them, not the code). Help → What's New shows
//! the notes of the running version — or of the latest version before it that has some — whenever
//! asked, seen or not.

/// The enums, one per file.
mod enums {
    pub(super) mod way;
}
/// The structs, one per file.
mod structs {
    pub(super) mod choices;
    pub(super) mod item;
    pub(super) mod news;
    pub(super) mod notes;
    pub(super) mod text;
}
/// The code: the texts and the notes, reading the bundled notes, the choices, the record after an
/// update, the page.
mod implementations {
    pub(super) mod bundled_notes;
    mod choices;
    mod news;
    pub(super) mod notes;
    pub(super) mod page;
    mod text;
    pub(super) mod update_record;
    mod way;
}

pub use enums::way::Way;
use implementations::bundled_notes::{all_notes, latest_up_to, notes_of_minor, parse_version};
use implementations::notes::RUNNING;
#[cfg(test)]
use implementations::page::date_label;
pub use implementations::page::{render, save};
pub use implementations::update_record::after_update;
pub use structs::choices::Choices;
pub use structs::item::Item;
pub use structs::news::News;
pub use structs::notes::Notes;
pub use structs::text::Text;
