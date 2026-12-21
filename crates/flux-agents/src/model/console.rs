//! Console session rows, filters, selection, timestamps and question picks.

/// Enums, one per file.
mod enums {
    pub(super) mod row_id;
    pub(super) mod section;
}
/// Structs, one per file.
mod structs {
    pub(super) mod picks;
    pub(super) mod quick_question;
    pub(super) mod row;
    pub(super) mod row_key;
}
/// Methods, trait implementations and free functions.
mod implementations {
    mod picks;
    pub(super) mod quick_question;
    pub(super) mod rows;
    pub(super) mod selection;
    pub(super) mod timestamps;
}

pub(crate) use enums::row_id::RowId;
pub(crate) use enums::section::Section;
pub(crate) use implementations::quick_question::quick_question;
pub(crate) use implementations::rows::{agent_counts, group_counts, row_names, rows};
pub(crate) use implementations::selection::{next_selected_for_live_session, session_id};
pub(crate) use implementations::timestamps::{resets_at, seconds, short_when, worked_ago};
pub(crate) use structs::picks::Picks;
pub(crate) use structs::quick_question::QuickQuestion;
pub(crate) use structs::row::Row;
pub(crate) use structs::row_key::RowKey;
