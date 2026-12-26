use flux_board::Placement;

/// Board state relevant to the progress strip (derived from [`flux_board::Deck`] or empty when no
/// board is attached to the chat).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct BoardHint {
    pub placement: Placement,
    pub has_board: bool,
    pub has_news: bool,
}
