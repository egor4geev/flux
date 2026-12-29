//! Unified-diff parsing, forward preview, and reverse reconstruction for Codex `fileChange` items.
//!
//! Codex CLI 0.178.0 reports `fileChange` entries in four shapes (`PROTOCOL.md`):
//! - `add`: `diff` is the full new file text.
//! - `delete`: `diff` is the full removed file text.
//! - `update` (`move_path: null`): `diff` is unified hunks without `---`/`+++` file headers.
//! - `update` (`move_path: Some(dest)`): unified hunks followed by `\n\nMoved to: <dest>`.
//!
//! Flux rollback and the Commit changelist need full before/after file text ([`FileDiff`]). We
//! reconstruct `old_text` by reverse-applying hunks against the post-edit file on disk (falling
//! back to forward-applying against a pre-edit snapshot when available), verify every context line,
//! handle mismatches explicitly, and never infer file creation (`old_text: None`) from a missing
//! original.
//!
//! [`FileDiff`]: flux_agent::FileDiff

/// The enums, one per file.
mod enums {
    pub(super) mod file_change_kind;
}
/// The structs, one per file.
mod structs {
    pub(super) mod file_change_entry;
    pub(super) mod hunk;
    pub(super) mod hunk_line;
    pub(super) mod source_line;
}
/// The code: the reading of Codex's file changes, the reconstruction of the diffs, the edit
/// previews and the unified hunk engine.
mod implementations {
    pub(super) mod change_parsing;
    pub(super) mod diff_reconstruction;
    pub(super) mod edit_previews;
    pub(super) mod hunk_application;
}

pub use enums::file_change_kind::FileChangeKind;
pub(crate) use implementations::change_parsing::{history_item, project_changes};
pub use implementations::change_parsing::{parse_file_changes, strip_move_suffix};
pub(crate) use implementations::diff_reconstruction::history_file_diffs;
pub use implementations::diff_reconstruction::{reconstruct_file_diffs, snapshot_before};
pub use implementations::edit_previews::{build_edit_proposal, structured_patch};
use implementations::hunk_application::parse_hunks;
pub use implementations::hunk_application::{apply_hunks_forward, apply_hunks_reverse};
pub use structs::file_change_entry::FileChangeEntry;
use structs::hunk::Hunk;
use structs::hunk_line::HunkLine;
use structs::source_line::SrcLine;
