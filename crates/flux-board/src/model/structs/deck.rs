use std::time::Instant;

use crate::api::{BoardPoint, BoardQuestion};
use crate::{Board, Placement};

/// Chat-local board state. The workspace owns the one live renderer shared by all tabs.
#[derive(Clone, Debug)]
pub struct Deck {
    pub(in crate::model) boards: Vec<Board>,
    pub(in crate::model) current: Option<usize>,
    pub(in crate::model) placement: Placement,
    /// An explicitly collapsed empty panel keeps a return target in the corner.
    pub(in crate::model) empty_thumbnail: bool,
    /// Full only because the current chat is too narrow for a split.
    pub(in crate::model) narrow_full: bool,
    /// Whether agent attention may open the board from `Thumbnail` (never un-hides `Hidden`).
    pub(in crate::model) auto_open: bool,
    pub(in crate::model) selected_by_user: bool,
    pub(in crate::model) has_news: bool,
    pub(in crate::model) revision: u64,
    /// Width fraction of the board in `Placement::Side` (0.34..=0.74).
    pub(in crate::model) side_fraction: f32,
    /// Until when the header shows "<Agent> is showing" after an agent-triggered show.
    pub(in crate::model) shown_by_agent_until: Option<Instant>,
    /// Pointer highlight waiting for the board to open (or just requested).
    pub(in crate::model) pending_point: Option<BoardPoint>,
    /// Active question raised on the board (synced with the chat progress strip).
    pub(in crate::model) pending_question: Option<BoardQuestion>,
}
