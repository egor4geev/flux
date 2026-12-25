//! The log's logic without a window: what a log shows (`LogScope`), the selected commits (`LogSelection`), the labels of commits, the
//! dates (the local offset, days, a day's text, a commit's time), the rows of commits as data, a
//! columns that fit, the commits HEAD leads to, a file's history (its revisions, the sides of a revision's diff, a file's path in its repository).

/// The enums, one per file.
mod enums {
    pub(super) mod branch_row;
    pub(super) mod log_scope;
}
/// The structs, one per file.
mod structs {
    pub(super) mod label;
    pub(super) mod log_columns;
    pub(super) mod log_selection;
    pub(super) mod reach;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod branch_rows;
    pub(super) mod commit_rows;
    pub(super) mod dates;
    pub(super) mod empty_history;
    pub(super) mod file_history;
    mod log_columns;
    pub(super) mod log_scope;
    mod reach;
    pub(super) mod ref_labels;
}

pub(crate) use enums::branch_row::BranchRow;
pub use enums::log_scope::LogScope;
pub(crate) use implementations::branch_rows::{TAGS, branch_rows, section_rows};
pub(crate) use implementations::commit_rows::frequent_authors;
pub(crate) use implementations::commit_rows::moved_rows;
pub(crate) use implementations::commit_rows::new_commits;
pub(crate) use implementations::dates::format_day;
pub(crate) use implementations::dates::format_full_time;
pub use implementations::dates::format_time;
pub use implementations::dates::local_offset;
pub(crate) use implementations::dates::parse_day;
pub(crate) use implementations::empty_history::empty_history;
pub(crate) use implementations::file_history::history_sides;
pub use implementations::file_history::relative_in_repo;
pub(crate) use implementations::file_history::split_revisions;
pub(crate) use implementations::ref_labels::{commit_labels, labels_at};
pub(crate) use structs::label::Label;
pub(crate) use structs::log_columns::LogColumns;
pub use structs::log_selection::LogSelection;
pub(crate) use structs::reach::Reach;
