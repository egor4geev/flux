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

pub(in crate::agents) use enums::row_id::RowId;
pub(in crate::agents) use enums::section::Section;
pub(in crate::agents) use implementations::quick_question::quick_question;
pub(in crate::agents) use implementations::rows::{agent_counts, group_counts, row_names, rows};
pub(in crate::agents) use implementations::selection::{
    next_selected_for_live_session, session_id,
};
pub(in crate::agents) use implementations::timestamps::{
    resets_at, seconds, short_when, worked_ago,
};
pub(in crate::agents) use structs::picks::Picks;
pub(in crate::agents) use structs::quick_question::QuickQuestion;
pub(in crate::agents) use structs::row::Row;
pub(in crate::agents) use structs::row_key::RowKey;
