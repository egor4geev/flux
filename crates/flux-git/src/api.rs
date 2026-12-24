//! Requests, results and events shared with callers of the git commands.

/// The enums, one per file.
mod enums {
    pub(super) mod chunk_kind;
    pub(super) mod commit_content;
    pub(super) mod conflict_side;
    pub(super) mod file_status;
    pub(super) mod git_error;
    pub(super) mod hunk_kind;
    pub(super) mod merge_how;
    pub(super) mod pull_mode;
    pub(super) mod rebase_action;
    pub(super) mod ref_kind;
    pub(super) mod repo_event;
    pub(super) mod repo_state;
    pub(super) mod reset_mode;
    pub(super) mod update_method;
}
/// The structs, one per file.
mod structs {
    pub(super) mod blame;
    pub(super) mod blame_commit;
    pub(super) mod blocked;
    pub(super) mod commit_details;
    pub(super) mod commit_file;
    pub(super) mod commit_info;
    pub(super) mod commit_request;
    pub(super) mod commit_result;
    pub(super) mod conflict_versions;
    pub(super) mod deleted_branch;
    pub(super) mod file_revision;
    pub(super) mod log_filter;
    pub(super) mod push_progress;
    pub(super) mod push_request;
    pub(super) mod push_result;
    pub(super) mod rebase_entry;
    pub(super) mod remote;
    pub(super) mod repo_status;
    pub(super) mod rollback_file;
    pub(super) mod stash;
    pub(super) mod stash_request;
    pub(super) mod update_result;
}
/// Error messages and conversions.
mod implementations {
    mod git_error;
}

pub use enums::chunk_kind::ChunkKind;
pub use enums::commit_content::CommitContent;
pub use enums::conflict_side::ConflictSide;
pub use enums::file_status::FileStatus;
pub use enums::git_error::GitError;
pub use enums::hunk_kind::HunkKind;
pub use enums::merge_how::MergeHow;
pub use enums::pull_mode::PullMode;
pub use enums::rebase_action::RebaseAction;
pub use enums::ref_kind::RefKind;
pub use enums::repo_event::RepoEvent;
pub use enums::repo_state::RepoState;
pub use enums::reset_mode::ResetMode;
pub use enums::update_method::UpdateMethod;
pub use structs::blame::Blame;
pub use structs::blame_commit::BlameCommit;
pub use structs::blocked::Blocked;
pub use structs::commit_details::CommitDetails;
pub use structs::commit_file::CommitFile;
pub use structs::commit_info::CommitInfo;
pub use structs::commit_request::CommitRequest;
pub use structs::commit_result::CommitResult;
pub use structs::conflict_versions::ConflictVersions;
pub use structs::deleted_branch::DeletedBranch;
pub use structs::file_revision::FileRevision;
pub use structs::log_filter::LogFilter;
pub use structs::push_progress::PushProgress;
pub use structs::push_request::PushRequest;
pub use structs::push_result::PushResult;
pub use structs::rebase_entry::RebaseEntry;
pub use structs::remote::Remote;
pub use structs::repo_status::RepoStatus;
pub use structs::rollback_file::RollbackFile;
pub use structs::stash::Stash;
pub use structs::stash_request::StashRequest;
pub use structs::update_result::UpdateResult;
