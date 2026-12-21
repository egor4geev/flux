//! The commit window's logic without a window: the tree of changes (groups, directories, rows and
//! their checkboxes), the agents' changelists, what a partly checked file commits and what a commit
//! asks of each repository, a commit during a merge and the banner of an operation in progress,
//! the request for an agent's commit message and its answer, the message history's items.

/// The enums, one per file.
mod enums {
    pub(super) mod banner_action;
    pub(super) mod group_kind;
    pub(super) mod row_key;
    pub(super) mod row_kind;
}
/// The structs, one per file.
mod structs {
    pub(super) mod claude_file;
    pub(super) mod claude_groups;
    pub(super) mod claude_list;
    pub(super) mod claude_target;
    pub(super) mod dir_tree;
    pub(super) mod included;
    pub(super) mod message_file;
    pub(super) mod repo_label;
    pub(super) mod row;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod change_rows;
    pub(super) mod claude_groups;
    pub(super) mod committing;
    pub(super) mod dir_tree;
    pub(super) mod group_kind;
    pub(super) mod merge_commits;
    pub(super) mod message_generation;
    pub(super) mod message_history;
    pub(super) mod row;
}

pub(crate) use enums::banner_action::BannerAction;
pub(crate) use enums::group_kind::GroupKind;
pub(crate) use enums::row_key::RowKey;
pub(crate) use enums::row_kind::RowKind;
pub(crate) use implementations::change_rows::aggregate;
pub(crate) use implementations::change_rows::build_rows;
pub(in crate::git) use implementations::change_rows::checkable;
pub(crate) use implementations::change_rows::partial_content;
pub(in crate::git) use implementations::change_rows::places;
pub(crate) use implementations::change_rows::row_id;
pub(in crate::git) use implementations::change_rows::rows_under;
pub(in crate::git) use implementations::claude_groups::claude_lists_from;
pub(in crate::git) use implementations::claude_groups::committed_files_for_stopped;
pub(in crate::git) use implementations::committing::commit_requests;
pub(crate) use implementations::merge_commits::banner_text;
pub(crate) use implementations::merge_commits::merge_commit_problem;
pub(crate) use implementations::message_generation::clean_message;
pub(in crate::git) use implementations::message_generation::file_name;
pub(crate) use implementations::message_generation::message_prompt;
pub(crate) use implementations::message_generation::unified_diff;
pub(in crate::git) use implementations::message_history::history_label;
pub(crate) use structs::claude_file::ClaudeFile;
pub(crate) use structs::claude_groups::ClaudeGroups;
pub(crate) use structs::claude_list::ClaudeList;
pub(in crate::git) use structs::claude_target::ClaudeTarget;
pub(in crate::git) use structs::included::Included;
pub(crate) use structs::message_file::MessageFile;
pub(crate) use structs::repo_label::RepoLabel;
pub(crate) use structs::row::Row;

use implementations::change_rows::{file_row, split_relative};
use structs::dir_tree::DirTree;
