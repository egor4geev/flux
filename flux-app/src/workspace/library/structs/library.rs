use flux_board::{BoardSource, BoardStore, SavedBoardSummary};
use std::sync::mpsc::Sender;

pub(in crate::workspace::library) type Job = Box<dyn FnOnce(&BoardStore) + Send>;

/// Metadata is shared by all windows. A single FIFO orders writes including delete after save.
pub(in crate::workspace::library) struct Library {
    pub(in crate::workspace::library) rows: Vec<(SavedBoardSummary, BoardSource)>,
    pub(in crate::workspace::library) store: Option<BoardStore>,
    pub(in crate::workspace::library) writer: Option<Sender<Job>>,
    pub(in crate::workspace::library) failed: bool,
}
