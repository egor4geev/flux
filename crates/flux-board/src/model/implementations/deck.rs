use std::sync::Arc;
use std::time::{Duration, Instant};

use flux_web::{Document, Event};
use serde_json::Value;

use crate::api::{BoardPoint, BoardQuestion};
use crate::model::implementations::geometry::{DEFAULT_SIDE_FRACTION, clamp_side_fraction};
use crate::{Board, Deck, Placement, PlacementPreference, SavedBoard, SavedDeck, StretchTarget};

/// Only explicit UI actions create this volatile board.
pub const PREVIEW_ID: &str = "flux.local-preview";

const AGENT_SHOWING_DURATION: Duration = Duration::from_millis(3200);

pub(in crate::model) fn default_auto_open() -> bool {
    true
}

impl Default for Deck {
    fn default() -> Self {
        Self {
            boards: Vec::new(),
            current: None,
            placement: Placement::Thumbnail,
            narrow_full: false,
            empty_thumbnail: false,
            auto_open: true,
            selected_by_user: false,
            has_news: false,
            revision: 0,
            side_fraction: DEFAULT_SIDE_FRACTION,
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

    pub fn rest_placement(&self) -> Placement {
        if self.placement == Placement::Hidden {
            Placement::Hidden
        } else {
            Placement::Thumbnail
        }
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

    pub fn is_open(&self) -> bool {
        matches!(
            self.placement,
            Placement::Side | Placement::Top | Placement::Full
        )
    }

    /// True when a floating corner thumbnail should be rendered, including after collapsing an empty panel.
    pub fn has_visible_thumbnail(&self) -> bool {
        self.placement == Placement::Thumbnail && (self.empty_thumbnail || self.has_boards())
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

    pub fn open_placement(&self, wide: bool) -> Placement {
        if wide {
            Placement::Side
        } else {
            Placement::Full
        }
    }

    pub fn open(&mut self, wide: bool) -> Placement {
        self.place(self.open_placement(wide));
        self.narrow_full = !wide;
        self.placement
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
        if (id == crate::PREVIEW_ID) != document.preview().is_some() {
            return Err("Reserved local preview id");
        }
        if id.trim().is_empty() || id.len() > 128 || title.trim().is_empty() || title.len() > 512 {
            return Err("Invalid board name or title");
        }
        let now = Instant::now();
        let index = self
            .boards
            .iter()
            .position(|b| b.id == id)
            .unwrap_or(self.boards.len());
        self.empty_thumbnail = false;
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
            self.open(wide);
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
        self.empty_thumbnail = placement == Placement::Thumbnail
            && !self.has_boards()
            && (self.is_open() || self.empty_thumbnail);
        self.narrow_full = false;
        self.placement = match placement {
            Placement::Top => Placement::Side,
            other => other,
        };
        if self.live_candidate().is_some() {
            self.has_news = false;
            if let Some(current) = self.current.and_then(|i| self.boards.get_mut(i)) {
                current.unread = false;
            }
        }
    }

    pub fn set_auto_open(&mut self, enabled: bool) {
        self.auto_open = enabled;
    }

    pub fn toggle(&mut self, wide: bool) -> Placement {
        if self.is_open() {
            self.collapse()
        } else {
            self.open(wide)
        }
    }

    /// A recalled board always collapses into the corner, even after a previous dismissal.
    pub fn collapse(&mut self) -> Placement {
        self.tuck()
    }

    pub fn tuck(&mut self) -> Placement {
        self.selected_by_user = false;
        self.place(Placement::Thumbnail);
        self.placement
    }

    pub fn dismiss(&mut self) -> Placement {
        self.selected_by_user = false;
        self.place(Placement::Hidden);
        self.placement
    }

    pub fn toggle_full(&mut self, wide: bool) -> Placement {
        if self.placement == Placement::Full {
            if wide { self.open(true) } else { self.tuck() }
        } else {
            self.place(Placement::Full);
            Placement::Full
        }
    }

    pub fn needs_width_adaptation(&self, wide: bool) -> bool {
        (self.placement == Placement::Side && !wide) || (self.narrow_full && wide)
    }

    pub fn adapt_to_width(&mut self, wide: bool) -> bool {
        if !self.needs_width_adaptation(wide) {
            return false;
        }
        self.placement = self.open_placement(wide);
        self.narrow_full = !wide;
        true
    }

    pub fn set_side_fraction(&mut self, fraction: f32) {
        self.side_fraction = clamp_side_fraction(fraction);
    }

    pub fn commit_stretch(&mut self, target: StretchTarget) {
        self.side_fraction = clamp_side_fraction(target.side_fraction);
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
        if b.document.preview().is_some() {
            return Err("Local previews use the development server");
        }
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
                self.open(wide);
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
            // Only a trusted UI action may resolve an outstanding question or network prompt.
            Event::Fetch { .. }
            | Event::FetchBlocked { .. }
            | Event::Answer { .. }
            | Event::Note { .. } => false,
        }
    }

    /// Captures durable per-chat board state (pages, latest data, and placement) without any
    /// WebKit runtime state, snapshots, pending pointers, or pending questions.
    pub fn to_saved(&self) -> Option<SavedDeck> {
        // A live page can contain private development data. Never copy it or its
        // origin grant into chat history. Other tabs remain independently durable.
        let boards: Vec<_> = self
            .boards
            .iter()
            .filter(|b| b.document.preview().is_none())
            .map(|b| SavedBoard {
                id: b.id.clone(),
                title: b.title.clone(),
                html: b.document.html().to_owned(),
                data: b.document.data().clone(),
            })
            .collect();
        let fallback = boards.first()?;
        let current_id = self
            .current()
            .filter(|b| b.document.preview().is_none())
            .map(|b| b.id.clone())
            .unwrap_or_else(|| fallback.id.clone());
        Some(SavedDeck {
            boards,
            current_id: Some(current_id),
            placement: if self.narrow_full {
                Placement::Side
            } else {
                self.placement
            },
            preference: PlacementPreference::Side,
            rest: self.rest_placement(),
            auto_open: self.auto_open,
            has_news: self.has_news,
            side_fraction: Some(self.side_fraction),
            top_fraction: None,
        })
    }

    /// Restores a previously saved chat deck. Re-validates every document under `Document::new`
    /// limits and leaves all WebKit flags, snapshots, pointers, and questions clean.
    pub fn from_saved(saved: SavedDeck) -> Self {
        let mut boards = Vec::new();
        let mut revision = 0_u64;
        for entry in saved.boards {
            if entry.id == crate::PREVIEW_ID
                || entry.id.trim().is_empty()
                || entry.id.len() > 128
                || entry.title.trim().is_empty()
                || entry.title.len() > 512
                || boards.iter().any(|b: &Board| b.id == entry.id)
            {
                continue;
            }
            let Ok(document) = Document::new(entry.html, entry.data) else {
                continue;
            };
            revision += 1;
            boards.push(Board {
                id: entry.id,
                title: entry.title,
                document,
                revision,
                snapshot: None,
                unread: false,
                native_failed: false,
                ready: false,
                updated_at: None,
                reported_size: None,
                last_error: None,
            });
        }
        if boards.is_empty() {
            return Self::default();
        }
        let current = saved
            .current_id
            .as_deref()
            .and_then(|id| boards.iter().position(|b| b.id == id))
            .or(Some(0));
        let is_open = matches!(
            saved.placement,
            Placement::Side | Placement::Top | Placement::Full
        );
        Self {
            boards,
            current,
            placement: if saved.placement == Placement::Top {
                Placement::Side
            } else {
                saved.placement
            },
            narrow_full: false,
            empty_thumbnail: false,
            auto_open: saved.auto_open,
            selected_by_user: false,
            has_news: saved.has_news && !is_open,
            revision,
            side_fraction: clamp_side_fraction(
                saved.side_fraction.unwrap_or(DEFAULT_SIDE_FRACTION),
            ),
            shown_by_agent_until: None,
            pending_point: None,
            pending_question: None,
        }
    }

    /// Removes a page from the deck. Keeps the active board unchanged when removing a neighbor,
    /// clears stale pointers/news, and collapses the panel cleanly when the last board is closed.
    pub fn remove(&mut self, id: &str) -> bool {
        let Some(index) = self.boards.iter().position(|b| b.id == id) else {
            return false;
        };
        self.boards.remove(index);
        if self
            .pending_point
            .as_ref()
            .is_some_and(|point| point.board_id == id)
        {
            self.pending_point = None;
        }
        if self.boards.is_empty() {
            self.current = None;
            self.selected_by_user = false;
            self.has_news = false;
            self.pending_point = None;
            self.empty_thumbnail = false;
            self.narrow_full = false;
            if self.placement != Placement::Hidden {
                self.placement = Placement::Thumbnail;
            }
        } else {
            if let Some(current) = self.current {
                if current == index {
                    self.current = Some(index.min(self.boards.len() - 1));
                } else if current > index {
                    self.current = Some(current - 1);
                }
            }
            if self.is_open() {
                if let Some(active) = self.current.and_then(|i| self.boards.get_mut(i)) {
                    active.unread = false;
                }
                if !self.boards.iter().any(Board::has_unread) {
                    self.has_news = false;
                }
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

        // Toggle restores open, then collapses into the corner.
        assert_eq!(deck.toggle(true), Placement::Side);
        assert!(!deck.has_news());
        assert_eq!(deck.toggle(true), Placement::Thumbnail);
    }

    #[test]
    fn narrow_fallback_does_not_override_explicit_full() {
        let mut deck = Deck::default();
        show(&mut deck, "plan", true);
        assert_eq!(deck.side_fraction(), 0.5);
        assert!(deck.adapt_to_width(false));
        assert_eq!(deck.placement(), Placement::Full);
        assert_eq!(deck.to_saved().unwrap().placement, Placement::Side);
        assert!(deck.adapt_to_width(true));
        assert_eq!(deck.placement(), Placement::Side);
        deck.toggle_full(true);
        assert!(!deck.adapt_to_width(false));
        assert!(!deck.adapt_to_width(true));
        assert_eq!(deck.toggle_full(false), Placement::Thumbnail);
    }

    #[test]
    fn legacy_top_restores_pages_at_side_and_cannot_hide_on_collapse() {
        let mut deck = Deck::default();
        show(&mut deck, "first", true);
        show(&mut deck, "second", true);
        deck.update("second", json!({"answer":42})).unwrap();
        let mut saved = serde_json::to_value(deck.to_saved().unwrap()).unwrap();
        saved["placement"] = json!("top");
        saved["preference"] = json!("top");
        saved["rest"] = json!("hidden");
        saved["side_fraction"] = json!(0.61);
        let mut restored = Deck::from_saved(serde_json::from_value(saved).unwrap());
        assert_eq!(restored.placement(), Placement::Side);
        assert_eq!(restored.side_fraction(), 0.61);
        assert_eq!(restored.boards().len(), 2);
        assert_eq!(restored.current().unwrap().document().data()["answer"], 42);
        assert_eq!(restored.collapse(), Placement::Thumbnail);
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

    #[test]
    fn local_preview_is_not_restored_or_copied_into_history() {
        use std::{
            io::{Read, Write},
            net::TcpListener,
        };
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let target =
            flux_web::PreviewTarget::parse(&listener.local_addr().unwrap().to_string()).unwrap();
        let worker = std::thread::spawn(move || {
            let (mut client, _) = listener.accept().unwrap();
            let mut request = [0; 1024];
            let _ = client.read(&mut request).unwrap();
            client.write_all(b"HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: 7\r\n\r\nprivate").unwrap();
        });
        let page = target.load_document().unwrap();
        worker.join().unwrap();
        let mut deck = Deck::default();
        deck.show(
            crate::PREVIEW_ID.into(),
            "Development".into(),
            page.clone(),
            true,
            true,
        )
        .unwrap();
        assert!(deck.to_saved().is_none());
        show(&mut deck, "offline", true);
        deck.show(
            crate::PREVIEW_ID.into(),
            "Development".into(),
            page,
            true,
            true,
        )
        .unwrap();
        assert!(
            deck.show(
                crate::PREVIEW_ID.into(),
                "Overwrite".into(),
                Document::new("x".into(), json!({})).unwrap(),
                true,
                true
            )
            .is_err()
        );
        assert!(deck.update(crate::PREVIEW_ID, json!({})).is_err());
        let saved = deck.to_saved().unwrap();
        assert_eq!(saved.boards.len(), 1);
        assert_eq!(saved.current_id.as_deref(), Some("offline"));
        assert!(!serde_json::to_string(&saved).unwrap().contains("private"));
    }

    #[test]
    fn saved_deck_restores_id_html_latest_data_and_placement_without_reviving_runtime_state() {
        let mut deck = Deck::default();
        let doc = Document::new("<h1>Tasks</h1>".into(), json!({"step": 1})).unwrap();
        deck.show("tasks".into(), "Tasks".into(), doc, true, true)
            .unwrap();
        deck.update("tasks", json!({"step": 2, "done": true}))
            .unwrap();
        let rev = deck.current().unwrap().revision();
        deck.set_ready("tasks", rev, true);
        deck.set_snapshot("tasks", rev, Arc::from([1, 2, 3]));
        deck.point(Some("tasks"), "#item".into(), true).unwrap();
        deck.ask(
            "q-1".into(),
            "Continue?".into(),
            vec!["Yes".into(), "No".into()],
            Some("tasks".into()),
        )
        .unwrap();
        deck.set_side_fraction(0.62);

        let saved = deck.to_saved().expect("non-empty deck saves");
        let restored = Deck::from_saved(saved);

        assert_eq!(restored.placement(), Placement::Side);
        assert_eq!(restored.rest_placement(), Placement::Thumbnail);
        assert!((restored.side_fraction() - 0.62).abs() < 0.001);
        let board = restored.current().expect("board restored");
        assert_eq!(board.id(), "tasks");
        assert_eq!(board.title(), "Tasks");
        assert_eq!(board.document().html(), "<h1>Tasks</h1>");
        assert_eq!(board.document().data(), &json!({"step": 2, "done": true}));
        // Never revive pending questions, pointers, snapshots, or WebKit ready/error state.
        assert!(restored.pending_question().is_none());
        assert!(restored.pending_point().is_none());
        assert!(!board.is_ready());
        assert!(board.snapshot().is_none());
        assert!(!board.native_failed());
        assert!(board.last_error().is_none());
    }

    #[test]
    fn saved_deck_preserves_explicit_dismissal_and_empty_deck_returns_none() {
        let mut deck = Deck::default();
        assert!(deck.to_saved().is_none());
        show(&mut deck, "notes", true);
        deck.dismiss();
        deck.update("notes", json!({"v": 2})).unwrap();
        assert!(deck.has_news());

        let restored = Deck::from_saved(deck.to_saved().unwrap());
        assert_eq!(restored.placement(), Placement::Hidden);
        assert_eq!(restored.rest_placement(), Placement::Hidden);
        assert!(restored.has_news());
        assert_eq!(restored.current().unwrap().id(), "notes");
        assert_eq!(restored.current().unwrap().document().data()["v"], 2);
    }

    #[test]
    fn collapsing_an_empty_board_keeps_auto_open_available_for_first_show() {
        let mut deck = Deck::default();
        deck.place(Placement::Side);
        assert_eq!(deck.collapse(), Placement::Thumbnail);
        assert!(deck.has_visible_thumbnail());
        show(&mut deck, "first", true);
        assert_eq!(deck.placement(), Placement::Side);

        // Explicit dismissal still prevents auto-open.
        let mut dismissed = Deck::default();
        dismissed.place(Placement::Side);
        assert_eq!(dismissed.dismiss(), Placement::Hidden);
        show(&mut dismissed, "first", true);
        assert_eq!(dismissed.placement(), Placement::Hidden);
    }

    #[test]
    fn removing_inactive_tabs_preserves_active_and_closing_last_collapses_cleanly() {
        let mut deck = Deck::default();
        show(&mut deck, "counter", true);
        show(&mut deck, "fx-desk", true);
        show(&mut deck, "fx-online", true);
        assert!(deck.select("fx-desk"));
        deck.update("fx-online", json!({"rate": 1})).unwrap();
        deck.point(Some("counter"), "#btn".into(), true).unwrap();

        // Removing a neighbor before the active tab keeps the active tab selected and clears its point.
        assert!(deck.remove("counter"));
        assert_eq!(deck.current().map(Board::id), Some("fx-desk"));
        assert!(deck.pending_point().is_none());
        assert_eq!(deck.boards().len(), 2);

        // Removing the unread neighbor after the active tab keeps active selected and clears unread news.
        assert!(deck.remove("fx-online"));
        assert_eq!(deck.current().map(Board::id), Some("fx-desk"));
        assert!(!deck.has_news());
        assert_eq!(deck.boards().len(), 1);

        // Removing the last tab resets current and collapses to Thumbnail without an empty thumbnail,
        // leaving auto-open ready for the next board.
        assert!(deck.remove("fx-desk"));
        assert!(!deck.has_boards());
        assert!(deck.current().is_none());
        assert_eq!(deck.placement(), Placement::Thumbnail);
        assert!(!deck.has_visible_thumbnail());

        show(&mut deck, "next", true);
        assert_eq!(deck.placement(), Placement::Side);
        assert_eq!(deck.current().map(Board::id), Some("next"));
    }
}
