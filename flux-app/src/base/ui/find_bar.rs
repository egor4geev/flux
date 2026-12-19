//! The find and replace bar in the active document (cmd-f, cmd-alt-f).
//!
//! One per window (held by Workspace), works with the active tab. Searches with
//! `flux_search::find_all` in the background over a snapshot of the text; the editor stores and
//! draws the matches (`Editor::set_search_highlights`) and also shifts them with its own edits
//! until fresh results arrive. The bar remembers the query, the toggles, and the outcome of the
//! last search.
//!
//! When we search and what we select ([`SearchMode`]):
//! - the query or a toggle changed — search "as you type": the current match becomes the first
//!   match that ends after the start of the selection, and it is selected in the editor;
//! - the document changed (while the bar is open) or the tab changed — the selection is left alone;
//! - after "replace" — the next match from the end of the inserted text is selected.

/// The enums, one per file.
mod enums {
    pub(super) mod counter;
    pub(super) mod search_mode;
    pub(super) mod status;
}
/// The structs, one per file.
mod structs {
    pub(super) mod find_bar;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod find_bar;
    pub(super) mod find_keys;
    pub(super) mod match_stepping;
    pub(super) mod search_text;
}

pub use implementations::find_keys::Deploy;
pub use implementations::find_keys::DeployReplace;
pub use implementations::find_keys::Dismiss;
pub use implementations::find_keys::FindNext;
pub use implementations::find_keys::FindPrevious;
pub use implementations::find_keys::FocusNextField;
pub use implementations::find_keys::ReplaceAll;
pub use implementations::find_keys::ReplaceNext;
pub use implementations::find_keys::SelectAllMatches;
pub use implementations::find_keys::SelectNextMatch;
pub use implementations::find_keys::SelectPreviousMatch;
pub use implementations::find_keys::ToggleCaseSensitive;
pub use implementations::find_keys::ToggleRegex;
pub use implementations::find_keys::ToggleWholeWord;
pub use implementations::find_keys::init;
pub(crate) use implementations::search_text::counter_label;
pub(crate) use implementations::search_text::escape_regex;
pub use structs::find_bar::FindBar;

use enums::counter::Counter;
use enums::search_mode::SearchMode;
use enums::status::Status;
use implementations::match_stepping::{exact_match, match_around, next_match, step_index};
use implementations::search_text::replaced_label;
