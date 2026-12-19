//! File contents at a revision: the base of the gutter markers and of the diff viewer.
//!
//! One long-lived `git cat-file --batch` per repository answers every request: starting git costs
//! ~15–20 ms, so a process per file would make opening the diff of fifty files take a second.
//!
//! The content is as stored, without the working tree's conversions: `--batch --filters` dies on
//! `<rev>:<path>` requests ("missing path", git 2.54). A repository with `core.autocrlf` keeps
//! `\n` in HEAD and `\r\n` on disk — the caller compares lines without the `\r`.

/// The structs, one per file.
mod structs {
    pub(super) mod batch;
    pub(super) mod blob_reader;
}
/// Methods by type and free functions by purpose.
mod implementations {
    mod batch;
    pub(super) mod batch_request;
    pub(super) mod binary_detection;
    mod blob_reader;
}

use implementations::batch_request::request;
pub use implementations::binary_detection::is_binary;
use structs::batch::Batch;
pub use structs::blob_reader::BlobReader;
