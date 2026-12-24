//! The rows of Git's lists and what stands beside them, the same in the commit panel, the log, the stashes, the diff and
//! the dialogs. Everything here is drawn from the data it is given and knows nothing of windows and lists: the caller has
//! the ids, the clicks, the menus and the virtual list.
//!
//! ```text
//! // A file: "☑ 🦀 theme.rs src   +2 −1  M".
//! rows::file(rows::row(id, RowLook { selected, focused }, ui, cx), &FileLine {
//!     name, dir: Some(dir), status, indent: 1, check: Some(checkbox), stats: Some((2, 1)),
//! }, ui)
//! // A group or a folder: "☑ ⌄ Changes 3"; `openness` turns the chevron ([`Disclosure::chevron`]).
//! rows::group(rows::row(…), GroupLine { name, count: Some(3), detail, strong: true, icon, openness, check, indent }, ui)
//! // A commit in a list: "⊸ The names of the palettes          2 d".
//! rows::commit(rows::row(…), &CommitLine { short, summary, author, age }, ui)
//! // A branch, a remote one, a tag.
//! rows::chip("origin/main", ChipKind::Remote, ui)
//! // The operation in progress, with its buttons.
//! rows::banner(repo, &Banner::new(&operation, current, conflicts, name_of)?, ui)
//! ```
//!
//! [`Disclosure::chevron`]: flux_base::motion::Disclosure::chevron

/// The enums, one per file.
mod enums {
    pub(super) mod chip_kind;
}
/// The structs, one per file.
mod structs {
    pub(super) mod commit_line;
    pub(super) mod commit_text;
    pub(super) mod file_line;
    pub(super) mod group_line;
    pub(super) mod row_look;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod banner;
    pub(super) mod chip_kind;
    pub(super) mod chips;
    pub(super) mod commit_lines;
    pub(super) mod commit_rows;
    pub(super) mod file_rows;
    pub(super) mod group_rows;
    pub(super) mod row;
    pub(super) mod sizes;
    pub(super) mod statuses;
}

pub(crate) use enums::chip_kind::ChipKind;
pub(crate) use implementations::banner::banner;
pub(crate) use implementations::chips::chip;
pub(crate) use implementations::commit_lines::commit_lines;
pub(crate) use implementations::commit_rows::commit;
pub(crate) use implementations::file_rows::file;
pub(crate) use implementations::group_rows::group;
pub(crate) use implementations::row::{row, row_height};
pub(crate) use implementations::statuses::{dialog_file, stats, status_mark};
pub(crate) use structs::commit_line::CommitLine;
pub(crate) use structs::commit_text::CommitText;
pub(crate) use structs::file_line::FileLine;
pub(crate) use structs::group_line::GroupLine;
pub(crate) use structs::row_look::RowLook;

use implementations::sizes::{INDENT, SMALL};
