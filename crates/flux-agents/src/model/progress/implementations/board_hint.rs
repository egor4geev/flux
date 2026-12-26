use flux_board::{Deck, Placement};

use crate::model::progress::BoardHint;

impl BoardHint {
    /// No board is attached to this chat (standalone / boardless mode).
    pub fn none() -> Self {
        Self {
            placement: Placement::Hidden,
            has_board: false,
            has_news: false,
        }
    }

    /// Reads placement, presence and unread-update flag from a chat's [`Deck`].
    pub fn from_deck(deck: &Deck) -> Self {
        Self {
            placement: deck.placement(),
            has_board: deck.current().is_some(),
            has_news: deck.has_news(),
        }
    }

    /// Whether a board pane is visibly open alongside, above, or over the chat.
    pub fn is_open(self) -> bool {
        self.has_board
            && matches!(
                self.placement,
                Placement::Side | Placement::Top | Placement::Full
            )
    }

    /// Whether a hidden board has new updates that the strip should offer to open.
    pub fn wants_attention(self) -> bool {
        self.has_board && self.placement == Placement::Hidden && self.has_news
    }
}
