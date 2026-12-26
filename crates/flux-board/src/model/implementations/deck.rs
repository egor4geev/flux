use std::sync::Arc;
use std::time::{Duration, Instant};

use flux_web::{Document, Event};
use serde_json::Value;

use crate::api::{BoardPoint, BoardQuestion};
use crate::model::implementations::geometry::{
    DEFAULT_SIDE_FRACTION, DEFAULT_TOP_FRACTION, clamp_side_fraction, clamp_top_fraction,
};
use crate::{Board, Deck, Placement, PlacementPreference, StretchTarget};

const AGENT_SHOWING_DURATION: Duration = Duration::from_millis(3200);

impl Default for Deck {
    fn default() -> Self {
        Self {
            boards: Vec::new(),
            current: None,
            placement: Placement::Thumbnail,
            preference: PlacementPreference::Auto,
            rest: Placement::Thumbnail,
            auto_open: true,
            selected_by_user: false,
            has_news: false,
            revision: 0,
            side_fraction: DEFAULT_SIDE_FRACTION,
            top_fraction: DEFAULT_TOP_FRACTION,
            shown_by_agent_until: None,
            pending_point: None,
            pending_question: None,
        }
    }
}

impl Deck {
    pub fn boards(&self) -> &[Board] {
        &self.boards
    }

    pub fn has_boards(&self) -> bool {
        !self.boards.is_empty()
    }

    pub fn current(&self) -> Option<&Board> {
        self.boards.get(self.current?)
    }

    pub fn placement(&self) -> Placement {
        self.placement
    }

    pub fn preference(&self) -> PlacementPreference {
        self.preference
    }

    pub fn rest_placement(&self) -> Placement {
        self.rest
    }

    pub fn auto_open(&self) -> bool {
        self.auto_open
    }

    pub fn has_news(&self) -> bool {
        self.has_news
    }

    pub fn side_fraction(&self) -> f32 {
        self.side_fraction
    }

    pub fn top_fraction(&self) -> f32 {
        self.top_fraction
    }

    pub fn is_open(&self) -> bool {
        matches!(
            self.placement,
            Placement::Side | Placement::Top | Placement::Full
        )
    }

    /// True when a floating corner thumbnail should be rendered (never on an empty chat).
    pub fn has_visible_thumbnail(&self) -> bool {
        self.placement == Placement::Thumbnail && !self.boards.is_empty()
    }

    pub fn shown_by_agent(&self, now: Instant) -> bool {
        self.shown_by_agent_until.is_some_and(|until| now < until)
    }

    pub fn pending_point(&self) -> Option<&BoardPoint> {
        self.pending_point.as_ref()
    }

    pub fn pending_question(&self) -> Option<&BoardQuestion> {
        self.pending_question.as_ref()
    }

    pub fn live_candidate(&self) -> Option<&Board> {
        match self.placement {
            Placement::Hidden | Placement::Thumbnail => None,
            _ => self.current(),
        }
    }

    /// Open placement chosen by the user's preference and current chat width.
    pub fn open_placement(&self, wide: bool) -> Placement {
        match self.preference {
            PlacementPreference::Auto => {
                if wide {
                    Placement::Side
                } else {
                    Placement::Top
                }
            }
            PlacementPreference::Side => Placement::Side,
            PlacementPreference::Top => Placement::Top,
        }
    }

    /// The agent can draw attention to a page but cannot undo a dismissal or replace a manual
    /// selection.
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
        let now = Instant::now();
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
            unread: false,
            native_failed: false,
            ready: false,
            updated_at: Some(now),
            reported_size: None,
            last_error: None,
        };
        if index == self.boards.len() {
            self.boards.push(board);
        } else {
            self.boards[index] = board;
        }
        let switch_to_new = self.current.is_none()
            || (attention && !self.selected_by_user && self.placement != Placement::Hidden);
        if switch_to_new {
            self.current = Some(index);
        }
        if attention
            && self.auto_open
            && self.current == Some(index)
            && self.placement == Placement::Thumbnail
        {
            self.placement = self.open_placement(wide);
            self.shown_by_agent_until = Some(now + AGENT_SHOWING_DURATION);
        } else if attention && self.is_open() && self.current == Some(index) {
            self.shown_by_agent_until = Some(now + AGENT_SHOWING_DURATION);
        }
        if self.current != Some(index) {
            self.boards[index].unread = true;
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
        if self.is_open() {
            self.boards[index].unread = false;
            self.has_news = false;
        }
        true
    }

    pub fn place(&mut self, placement: Placement) {
        self.placement = placement;
        match placement {
            Placement::Thumbnail => self.rest = Placement::Thumbnail,
            Placement::Hidden => self.rest = Placement::Hidden,
            Placement::Side | Placement::Top | Placement::Full => {
                if self.live_candidate().is_some() {
                    self.has_news = false;
                    if let Some(current) = self.current.and_then(|i| self.boards.get_mut(i)) {
                        current.unread = false;
                    }
                }
            }
        }
    }

    pub fn set_preference(&mut self, preference: PlacementPreference, wide: bool) {
        self.preference = preference;
        let next = self.open_placement(wide);
        self.place(next);
    }

    pub fn set_auto_open(&mut self, enabled: bool) {
        self.auto_open = enabled;
    }

    pub fn toggle(&mut self, wide: bool) -> Placement {
        if self.is_open() {
            self.collapse()
        } else {
            let next = self.open_placement(wide);
            self.place(next);
            next
        }
    }

    /// Collapses back to the last resting place (`Thumbnail` or `Hidden`).
    pub fn collapse(&mut self) -> Placement {
        self.selected_by_user = false;
        let target = if self.boards.is_empty() {
            Placement::Hidden
        } else {
            self.rest
        };
        self.placement = target;
        target
    }

    /// Collapses to the floating corner thumbnail and remembers it as the resting place.
    pub fn tuck(&mut self) -> Placement {
        self.selected_by_user = false;
        self.rest = Placement::Thumbnail;
        self.placement = Placement::Thumbnail;
        self.placement
    }

    /// Dismisses the board completely from the screen and remembers `Hidden` as the resting place.
    pub fn dismiss(&mut self) -> Placement {
        self.selected_by_user = false;
        self.rest = Placement::Hidden;
        self.placement = Placement::Hidden;
        self.placement
    }

    pub fn toggle_full(&mut self, wide: bool) -> Placement {
        if self.placement == Placement::Full {
            let next = self.open_placement(wide);
            self.place(next);
            next
        } else {
            self.place(Placement::Full);
            Placement::Full
        }
    }

    /// Adapts `Side`/`Top` automatically when chat width crosses the threshold under `Auto`.
    pub fn adapt_to_width(&mut self, wide: bool) -> bool {
        if self.preference != PlacementPreference::Auto {
            return false;
        }
        let target = match self.placement {
            Placement::Side | Placement::Top => {
                if wide {
                    Placement::Side
                } else {
                    Placement::Top
                }
            }
            _ => return false,
        };
        if target != self.placement {
            self.placement = target;
            true
        } else {
            false
        }
    }

    pub fn set_side_fraction(&mut self, fraction: f32) {
        self.side_fraction = clamp_side_fraction(fraction);
    }

    pub fn set_top_fraction(&mut self, fraction: f32) {
        self.top_fraction = clamp_top_fraction(fraction);
    }

    pub fn commit_stretch(&mut self, target: StretchTarget) {
        self.side_fraction = clamp_side_fraction(target.side_fraction);
        self.top_fraction = clamp_top_fraction(target.top_fraction);
        self.place(target.placement);
    }

    /// Data changes never move the page or open a hidden board.
    pub fn update(&mut self, id: &str, data: Value) -> Result<(), &'static str> {
        let visible = self.live_candidate().is_some_and(|b| b.id == id);
        let is_current = self.current().is_some_and(|b| b.id == id);
        let b = self
            .boards
            .iter_mut()
            .find(|b| b.id == id)
            .ok_or("Unknown board")?;
        b.document.update(data)?;
        self.revision += 1;
        b.revision = self.revision;
        b.native_failed = false;
        b.last_error = None;
        b.snapshot = None;
        b.updated_at = Some(Instant::now());
        if !is_current {
            b.unread = true;
        }
        self.has_news |= !visible;
        Ok(())
    }

    /// Highlights a selector on `board_id` (or current board). Opens from `Thumbnail` if
    /// `auto_open` is enabled; never overrides `Placement::Hidden`.
    pub fn point(
        &mut self,
        board_id: Option<&str>,
        selector: String,
        wide: bool,
    ) -> Result<BoardPoint, &'static str> {
        if selector.trim().is_empty() {
            return Err("Empty point selector");
        }
        let index = match board_id {
            Some(id) => self
                .boards
                .iter()
                .position(|b| b.id == id)
                .ok_or("Unknown board")?,
            None => self.current.ok_or("No active board")?,
        };
        let resolved_id = self.boards[index].id.clone();
        let point = BoardPoint {
            board_id: resolved_id,
            selector,
        };
        let can_switch = !self.selected_by_user || self.current == Some(index);
        if self.placement != Placement::Hidden && can_switch {
            self.current = Some(index);
            self.boards[index].unread = false;
            if self.placement == Placement::Thumbnail && self.auto_open {
                self.placement = self.open_placement(wide);
                self.shown_by_agent_until = Some(Instant::now() + AGENT_SHOWING_DURATION);
                self.has_news = false;
            }
        } else {
            self.boards[index].unread = true;
            self.has_news = true;
        }
        self.pending_point = Some(point.clone());
        Ok(point)
    }

    pub fn take_pending_point(&mut self) -> Option<BoardPoint> {
        self.pending_point.take()
    }

    /// Registers an active board question (for syncing with the chat progress strip).
    pub fn ask(
        &mut self,
        id: String,
        question: String,
        choices: Vec<String>,
        board_id: Option<String>,
    ) -> Result<BoardQuestion, &'static str> {
        if id.trim().is_empty() || question.trim().is_empty() || choices.is_empty() {
            return Err("Invalid board question");
        }
        if let Some(target) = board_id.as_deref()
            && !self.boards.iter().any(|b| b.id == target)
        {
            return Err("Unknown board");
        }
        let asked = BoardQuestion {
            id,
            board_id,
            question,
            choices,
        };
        self.pending_question = Some(asked.clone());
        if !self.is_open() {
            self.has_news = true;
        }
        Ok(asked)
    }

    pub fn resolve_question(&mut self, id: &str) -> bool {
        if self.pending_question.as_ref().is_some_and(|q| q.id == id) {
            self.pending_question = None;
            true
        } else {
            false
        }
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

    /// Marks whether the native page has painted its first frame for `(id, revision)`.
    pub fn set_ready(&mut self, id: &str, revision: u64, ready: bool) -> bool {
        let Some(b) = self
            .boards
            .iter_mut()
            .find(|b| b.id == id && b.revision == revision)
        else {
            return false;
        };
        b.ready = ready;
        true
    }

    /// Keep a crashed engine from reopening on every frame. A new revision may retry.
    pub fn fail_native_page(&mut self, id: &str, revision: u64) -> bool {
        let Some(board) = self
            .boards
            .iter_mut()
            .find(|b| b.id == id && b.revision == revision)
        else {
            return false;
        };
        board.native_failed = true;
        board.ready = false;
        board.last_error = Some("Page unavailable.".into());
        true
    }

    /// Applies an event reported by the native page for `(id, revision)`.
    pub fn apply_event(&mut self, id: &str, revision: u64, event: Event) -> bool {
        match event {
            Event::Ready => self.set_ready(id, revision, true),
            Event::Size { width, height } => {
                let Some(b) = self
                    .boards
                    .iter_mut()
                    .find(|b| b.id == id && b.revision == revision)
                else {
                    return false;
                };
                b.reported_size = Some((width, height));
                true
            }
            Event::Error { message } => {
                let Some(b) = self
                    .boards
                    .iter_mut()
                    .find(|b| b.id == id && b.revision == revision)
                else {
                    return false;
                };
                b.last_error = Some(message);
                true
            }
            // Only a trusted UI action may resolve an outstanding question.
            Event::Answer { .. } | Event::Note { .. } => false,
        }
    }

    /// Removes a page from the deck. When none remain, resets `current` and collapses if needed.
    pub fn remove(&mut self, id: &str) -> bool {
        let Some(index) = self.boards.iter().position(|b| b.id == id) else {
            return false;
        };
        self.boards.remove(index);
        if self.boards.is_empty() {
            self.current = None;
            self.selected_by_user = false;
            self.has_news = false;
            self.pending_point = None;
        } else if let Some(current) = self.current {
            if current == index {
                self.current = Some(index.min(self.boards.len() - 1));
            } else if current > index {
                self.current = Some(current - 1);
            }
        }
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
        assert!(!deck.has_visible_thumbnail());
        show(&mut deck, "one", false);
        assert!(deck.has_news() && deck.live_candidate().is_none());
        assert!(deck.has_visible_thumbnail());
        deck.place(Placement::Hidden);
        show(&mut deck, "two", true);
        assert_eq!(deck.placement(), Placement::Hidden);
        assert!(deck.select("one"));
        deck.place(Placement::Top);
        show(&mut deck, "two", true);
        assert_eq!(deck.live_candidate().unwrap().id(), "one");
        assert_eq!(deck.boards().len(), 2);
        assert!(deck.boards()[1].has_unread());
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

    #[test]
    fn dismiss_remembers_hidden_rest_and_point_respects_it() {
        let mut deck = Deck::default();
        show(&mut deck, "plan", true);
        assert_eq!(deck.placement(), Placement::Side);
        deck.dismiss();
        assert_eq!(deck.placement(), Placement::Hidden);
        assert_eq!(deck.rest_placement(), Placement::Hidden);

        let pt = deck.point(Some("plan"), "#beta2".into(), true).unwrap();
        assert_eq!(pt.selector, "#beta2");
        assert_eq!(deck.placement(), Placement::Hidden);
        assert!(deck.has_news());

        // Toggle restores open, then collapses back to Hidden.
        assert_eq!(deck.toggle(true), Placement::Side);
        assert!(!deck.has_news());
        assert_eq!(deck.toggle(true), Placement::Hidden);
    }

    #[test]
    fn auto_preference_adapts_to_width_and_manual_preference_sticks() {
        let mut deck = Deck::default();
        show(&mut deck, "plan", true);
        assert_eq!(deck.placement(), Placement::Side);
        assert!(deck.adapt_to_width(false));
        assert_eq!(deck.placement(), Placement::Top);
        deck.set_preference(PlacementPreference::Side, false);
        assert_eq!(deck.placement(), Placement::Side);
        assert!(!deck.adapt_to_width(false));
    }

    #[test]
    fn ready_and_question_events_apply_to_matching_revision() {
        let mut deck = Deck::default();
        show(&mut deck, "plan", true);
        let rev = deck.current().unwrap().revision();
        assert!(!deck.current().unwrap().is_ready());
        assert!(deck.apply_event("plan", rev, Event::Ready));
        assert!(deck.current().unwrap().is_ready());

        deck.ask(
            "q1".into(),
            "Engine?".into(),
            vec!["System".into(), "Embedded".into()],
            Some("plan".into()),
        )
        .unwrap();
        assert!(deck.pending_question().is_some());
        assert!(!deck.apply_event(
            "plan",
            rev,
            Event::Answer {
                id: "q1".into(),
                choice: 0
            }
        ));
        assert!(deck.pending_question().is_some());
        assert!(deck.resolve_question("q1"));
        assert!(!deck.resolve_question("q1"));
        assert!(deck.pending_question().is_none());
    }

    #[test]
    fn page_text_cannot_disable_the_engine_or_poison_later_revisions() {
        let mut deck = Deck::default();
        show(&mut deck, "plan", true);
        let rev = deck.current().unwrap().revision();
        assert!(deck.apply_event(
            "plan",
            rev,
            Event::Error {
                message: "Page unavailable.".into()
            }
        ));
        assert!(!deck.current().unwrap().native_failed());
        assert!(deck.fail_native_page("plan", rev));
        assert!(deck.current().unwrap().native_failed());
        deck.update("plan", json!({"n": 2})).unwrap();
        assert!(!deck.fail_native_page("plan", rev));
        assert!(!deck.current().unwrap().native_failed());
        assert!(deck.current().unwrap().last_error().is_none());
    }
}
