//! Project search (cmd-shift-f): an overlay window on top of the islands in the spirit of JetBrains
//! "Find in Files": a query field with toggles (case, whole word, regular expression), results
//! grouped by file (a group collapses when its header is clicked), and a preview of the selected
//! match.
//!
//! The search runs in the background (`flux_search::search_project`) after a short pause in typing.
//! Results arrive as a stream, one file at a time, and are inserted into the list in path order. A
//! new query cancels the previous search: it sets its cancellation flag and drops its task, so late
//! results never reach the window. The preview is a real read-only editor (`Editor::preview`): the
//! file is read from disk in the background, matches in it are highlighted, and the line of the
//! selected match is in the middle. The window asks the Workspace to open a match
//! ([`ProjectSearchEvent::Open`]): the Workspace opens the file and selects the spot in it, and the
//! window closes.
//!
//! The file mask («*.rs, !*_test.rs») narrows both the text and the files by name. Closed, the window
//! keeps the query, the filters, the collapsed files and the selected result; opened again, it
//! repeats the search and puts the new results in place of the old ones at once.
//!
//! Files by name (part 10.4): a query that can be a file's name also finds files, as ⌘P does —
//! «radme.md» gives `README.md` (`flux_search::match_file_names`: fuzzy, close matches only). They
//! come first, under the «Files» heading (a few, «N more files» shows the rest), and the text found
//! follows under «Text»; ↵ on a file opens it. A query with spaces or the characters of code, and a
//! regular expression, find no files. The project's files are walked in the background when the
//! window opens and matched off the UI thread; the text search never waits for them.

/// The structs, one per file.
mod structs {
    pub(super) mod preview;
    pub(super) mod search_dialog;
}
/// Methods and trait implementations by type, free functions by purpose.
mod implementations {
    pub(super) mod activity_indicator;
    pub(super) mod bindings;
    mod footer_view;
    pub(super) mod header_view;
    mod named_search;
    mod preview;
    mod preview_sync;
    mod preview_view;
    mod result_view;
    mod row_views;
    mod search_dialog;
    mod search_run;
    mod selection;
}

pub(crate) use crate::search::api::ProjectSearchEvent;
use implementations::activity_indicator::pulse;
use implementations::bindings::{
    Close, FocusEditor, NextField, OpenMatch, SelectFirstMatch, SelectLastMatch, SelectNextMatch,
    SelectNextPage, SelectPreviousMatch, SelectPreviousPage, ToggleCaseSensitive, ToggleRegex,
    ToggleWholeWord,
};
pub(crate) use implementations::bindings::{Toggle, init};
use implementations::header_view::NARROW;
use structs::preview::Preview;
pub(crate) use structs::search_dialog::ProjectSearch;
