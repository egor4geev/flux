use crate::{Board, Deck, Placement};
use flux_web::Document;
use serde_json::Value;
use std::sync::Arc;

impl Deck {
    pub fn boards(&self) -> &[Board] {
        &self.boards
    }
    pub fn current(&self) -> Option<&Board> {
        self.boards.get(self.current?)
    }
    pub fn placement(&self) -> Placement {
        self.placement
    }
    pub fn has_news(&self) -> bool {
        self.has_news
    }
    pub fn live_candidate(&self) -> Option<&Board> {
        match self.placement {
            Placement::Hidden | Placement::Thumbnail => None,
            _ => self.current(),
        }
    }

    /// The agent can draw attention to a page but cannot undo a dismissal or replace a manual selection.
    pub fn show(
        &mut self,
        id: String,
        title: String,
        document: Document,
        attention: bool,
        wide: bool,
    ) -> Result<(), &'static str> {
        if id.trim().is_empty() || id.len() > 128 || title.trim().is_empty() || title.len() > 512 {
            return Err("Invalid board name or title");
        }
        let index = self
            .boards
            .iter()
            .position(|b| b.id == id)
            .unwrap_or(self.boards.len());
        self.revision += 1;
        let board = Board {
            id,
            title,
            document,
            revision: self.revision,
            snapshot: None,
        };
        if index == self.boards.len() {
            self.boards.push(board);
        } else {
            self.boards[index] = board;
        }
        if self.current.is_none()
            || (attention && !self.selected_by_user && self.placement != Placement::Hidden)
        {
            self.current = Some(index);
        }
        if attention && self.current == Some(index) && self.placement == Placement::Thumbnail {
            self.placement = if wide {
                Placement::Side
            } else {
                Placement::Top
            };
        }
        self.has_news |= self.live_candidate().is_none() || self.current != Some(index);
        Ok(())
    }

    pub fn select(&mut self, id: &str) -> bool {
        let Some(index) = self.boards.iter().position(|b| b.id == id) else {
            return false;
        };
        self.current = Some(index);
        self.selected_by_user = true;
        self.has_news = false;
        true
    }

    pub fn place(&mut self, placement: Placement) {
        self.placement = placement;
        if self.live_candidate().is_some() {
            self.has_news = false;
        }
    }

    /// Data changes never move the page or open a hidden board.
    pub fn update(&mut self, id: &str, data: Value) -> Result<(), &'static str> {
        let visible = self.live_candidate().is_some_and(|b| b.id == id);
        let b = self
            .boards
            .iter_mut()
            .find(|b| b.id == id)
            .ok_or("Unknown board")?;
        b.document.update(data)?;
        self.revision += 1;
        b.revision = self.revision;
        b.snapshot = None;
        self.has_news |= !visible;
        Ok(())
    }

    /// A snapshot can arrive after an update or a tab change.
    pub fn set_snapshot(&mut self, id: &str, revision: u64, png: Arc<[u8]>) -> bool {
        let Some(b) = self
            .boards
            .iter_mut()
            .find(|b| b.id == id && b.revision == revision)
        else {
            return false;
        };
        b.snapshot = Some(png);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn show(deck: &mut Deck, id: &str, focus: bool) {
        deck.show(
            id.into(),
            id.into(),
            Document::new("<p>Test</p>".into(), Value::Null).unwrap(),
            focus,
            true,
        )
        .unwrap();
    }
    #[test]
    fn hidden_stays_hidden_and_manual_selection_wins() {
        let mut deck = Deck::default();
        assert!(deck.current().is_none());
        show(&mut deck, "one", false);
        assert!(deck.has_news() && deck.live_candidate().is_none());
        deck.place(Placement::Hidden);
        show(&mut deck, "two", true);
        assert_eq!(deck.placement(), Placement::Hidden);
        assert!(deck.select("one"));
        deck.place(Placement::Top);
        show(&mut deck, "two", true);
        assert_eq!(deck.live_candidate().unwrap().id(), "one");
        assert_eq!(deck.boards().len(), 2);
    }
    #[test]
    fn stale_snapshot_cannot_replace_new_data() {
        let mut deck = Deck::default();
        show(&mut deck, "one", true);
        let rev = deck.current().unwrap().revision();
        assert_eq!(deck.placement(), Placement::Side);
        deck.place(Placement::Thumbnail);
        deck.update("one", json!({"n":2})).unwrap();
        assert!(deck.has_news());
        assert!(!deck.set_snapshot("one", rev, Arc::from([1])));
        assert!(deck.set_snapshot("one", deck.current().unwrap().revision(), Arc::from([2])));
        assert_eq!(deck.current().unwrap().document().data()["n"], 2);
    }
}
