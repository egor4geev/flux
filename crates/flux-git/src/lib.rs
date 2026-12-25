//! Git without UI, through the git command line (as JetBrains IDEs do): SSH, hooks, credential
//! helpers, signing and the user's config work as they do in a terminal.
//!
//! - [`cli`] — running git: the binary, the environment, errors, cancellation;
//! - [`repo`] — repositories of a project: the one containing the root and those nested in it;
//! - [`status`] — `git status --porcelain=v2`: changed files, the branch, its upstream;
//! - [`blob`] — file contents at a revision (HEAD) through one long-lived `git cat-file --batch`;
//! - [`diff`] — line and word diffs of two texts (no git involved);
//! - [`commit`] — commits of chosen files, whole or partly, without touching the user's staging;
//! - [`rollback`] — returning files to their HEAD state;
//! - [`push`] — remotes, outgoing commits, push with progress;
//! - [`branch`] — branches and tags: listing, checkout, new, rename, delete, merge, rebase, compare;
//! - [`sync`] — fetch, pull, Update Project, fast-forward of a branch that isn't checked out;
//! - [`stash`] — stashes: list, files, create, apply / pop, unstash into a branch, drop, clear;
//! - [`ops`] — the operation in progress (merge, rebase…), continue / skip / abort, local changes
//!   in the way;
//! - [`conflict`] — conflicted files: their three versions, taking a side, marking resolved;
//! - [`merge3`] — three-way merge of texts (the merge tool);
//! - [`log`] — history: the log with filters, a commit in detail, the history of a file and of lines;
//! - [`history`] — operations on commits: cherry-pick, revert, reset, tags;
//! - [`rebase`] — rewriting history: interactive rebase, reword, squash, drop;
//! - [`blame`] — which commit last changed each line;
//! - [`ignore`] — adding paths to `.gitignore`;
//! - [`watch`] — changes in the working tree and in the git directory (HEAD, index, refs).
//!
//! Everything here blocks: call it from the background (gpui's `background_spawn`).

/// Contracts for git requests, results and events.
mod api;
/// Text diffs and three-way merges without git.
mod model {
    pub mod diff;
    pub mod merge3;
}
/// Git commands, repositories on disk and the working tree watcher.
mod services {
    pub mod blame;
    pub mod blob;
    pub mod branch;
    pub mod cli;
    pub mod commit;
    pub mod conflict;
    pub mod history;
    pub mod ignore;
    pub mod log;
    pub mod ops;
    pub mod push;
    pub mod rebase;
    pub mod repo;
    pub mod rollback;
    pub mod stash;
    pub mod status;
    pub mod sync;
    #[cfg(test)]
    pub(super) mod testing;
    pub mod watch;
    pub mod worktree;
}
#[cfg(test)]
use services::testing;

pub use blame::{Blame, BlameCommit, blame};
pub use blob::{BlobReader, is_binary};
pub use branch::{
    DeletedBranch, MergeHow, Ref, RefKind, Refs, check_branch_name, compare_commits, diff_changes,
    diff_files, is_not_fully_merged, unmerged_commits,
};
pub use cli::{Cancel, GitError};
pub use commit::{
    CommitContent, CommitFile, CommitRequest, CommitResult, head_message, recent_messages,
};
pub use conflict::{ConflictSide, ConflictVersions, conflict_versions};
pub use diff::{Hunk, HunkKind, apply_hunks, diff_lines, diff_words};
pub use history::{ResetMode, cherry_pick, create_tag, reset, revert};
pub use ignore::add_to_gitignore;
pub use log::{
    CommitDetails, FileRevision, LineCounts, LogCommit, LogFilter, branches_containing,
    commit_details, commit_line_counts, file_history, is_pushed, line_counts, line_history, log,
};
pub use merge3::{Chunk, ChunkKind, initial_result, merge3, resolve_simple};
pub use model::{diff, merge3};
pub use ops::{Blocked, Operation, Outcome, Pause, blocked_by, operation};
pub use push::{
    CommitInfo, PushProgress, PushRequest, PushResult, Remote, commit_files, outgoing, remotes,
};
pub use rebase::{RebaseAction, RebaseEntry, interactive_rebase, rebase_plan, reword};
pub use repo::{Repo, create_repo, find_repos, repo_for};
pub use rollback::{RollbackFile, rollback};
pub use services::{
    blame, blob, branch, cli, commit, conflict, history, ignore, log, ops, push, rebase, repo,
    rollback, stash, status, sync, watch, worktree,
};
pub use stash::{Stash, StashRequest, stash_changes, stash_files, stash_line_counts, stashes};
pub use status::{
    BranchState, ConflictKind, FileChange, FileStatus, RepoState, RepoStatus, StatusEntry,
    ignored_paths, status, untracked_dirs,
};
pub use sync::{FetchResult, PullMode, UpdateMethod, UpdateResult};
pub use watch::{RepoEvent, RepoWatcher};
pub use worktree::{
    WorktreeHandle, WorktreeInfo, common_git_dir, create_unique_worktree, create_worktree,
    list_worktrees, prune_worktrees, remove_worktree, sanitize_branch_name,
};
