//! The find and replace bar in the active document (cmd-f, cmd-alt-f).
//!
//! One per window (held by Workspace), works with the active tab. Searches with
//! `flux_search::find_all` in the background over a snapshot of the text; the editor stores and
//! draws the matches (`Editor::set_search_highlights`) and also shifts them with its own edits
//! until fresh results arrive. The bar remembers the query, the toggles, and the outcome of the
//! last search.
//!
//! When we search and what we select (`SearchMode`):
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
    pub(super) mod match_stepping;
    pub(super) mod rendering;
}

pub use structs::find_bar::FindBar;

use enums::counter::Counter;
use enums::search_mode::SearchMode;
use enums::status::Status;
use flux_base::find_bar::{
    DeployReplace, Dismiss, FocusNextField, ReplaceAll, ReplaceNext, SelectAllMatches,
    SelectNextMatch, SelectPreviousMatch, ToggleCaseSensitive, ToggleRegex, ToggleWholeWord,
    counter_label, escape_regex, replaced_label,
};
use implementations::match_stepping::{exact_match, match_around, next_match, step_index};
use implementations::rendering::find_field;
