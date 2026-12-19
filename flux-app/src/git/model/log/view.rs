//! The log's logic without a window: what a log shows (`LogScope`), the selected commits (`LogSelection`), the labels of commits, the
//! dates (the local offset, days, a day's text, a commit's time), the rows of commits as data, a
//! file's history (its revisions, the sides of a revision's diff, a file's path in its repository).

/// The enums, one per file.
mod enums {
    pub(super) mod log_scope;
}
/// The structs, one per file.
mod structs {
    pub(super) mod label;
    pub(super) mod log_selection;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod commit_rows;
    pub(super) mod dates;
    pub(super) mod file_history;
    pub(super) mod log_scope;
    pub(super) mod ref_labels;
}

pub use enums::log_scope::LogScope;
pub(in crate::git) use implementations::commit_rows::frequent_authors;
pub(in crate::git) use implementations::commit_rows::moved_rows;
pub(in crate::git) use implementations::commit_rows::new_commits;
pub(in crate::git) use implementations::dates::format_day;
pub(crate) use implementations::dates::format_time;
pub(crate) use implementations::dates::local_offset;
pub(in crate::git) use implementations::dates::parse_day;
pub(in crate::git) use implementations::file_history::history_sides;
pub use implementations::file_history::relative_in_repo;
pub(in crate::git) use implementations::file_history::split_revisions;
pub(in crate::git) use implementations::ref_labels::commit_labels;
pub(in crate::git) use implementations::ref_labels::section_refs;
pub(in crate::git) use structs::label::Label;
pub use structs::log_selection::LogSelection;
