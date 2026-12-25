//! The Conflicts dialog's logic without a window: its rows by repository, what the operation in
//! progress is, the names and changes of its sides, which files the merge tool takes, the files
//! whose merge tool the dialog opened, the conflicts left.

/// The enums, one per file.
mod enums {
    pub(super) mod row;
}
/// The structs, one per file.
mod structs {
    pub(super) mod from_dialog;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod dialog_rows;
    pub(super) mod from_dialog;
    pub(super) mod operation_in_progress;
}

pub(crate) use enums::row::Row;
pub(crate) use implementations::dialog_rows::build_rows;
pub(crate) use implementations::operation_in_progress::describe;
pub(crate) use implementations::operation_in_progress::mergeable;
pub use implementations::operation_in_progress::opened_from_dialog;
pub(crate) use implementations::operation_in_progress::remaining_after;
pub(crate) use implementations::operation_in_progress::side_changes;
pub(crate) use implementations::operation_in_progress::{
    accept_labels, next_step, resolved_note, whole_note,
};
pub(crate) use structs::from_dialog::FromDialog;
