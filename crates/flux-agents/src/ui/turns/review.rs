//! "Review" of a turn: a window with the files the agent changed, their changes one by one, and
//! what to do with them — keep, reject one, roll a file or the whole turn back.
//!
//! It compares each file as it was before the turn with what is on disk now, as a diff tab does:
//! what the user changed since is in sight too.

/// Structs, one per file.
mod structs {
    pub(super) mod review_file;
    pub(super) mod review_hunk;
    pub(super) mod turn_review;
}
/// Methods, trait implementations and free functions.
mod implementations {
    pub(super) mod drawing;
    pub(super) mod review_file;
    pub(super) mod turn_review;
}

use structs::review_file::ReviewFile;
use structs::review_hunk::ReviewHunk;
pub use structs::turn_review::TurnReview;
