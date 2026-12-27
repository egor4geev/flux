//! Pure state transitions, neighbor navigation, phone-frame geometry, and refresh prompt logic
//! for standalone board viewing (3.3).

use crate::api::gallery::SavedBoardSummary;
use crate::api::standalone::{StandaloneChatTarget, StandalonePageBounds, StandaloneRefreshStatus};
use crate::model::structs::standalone_session::StandaloneSession;

/// Boards narrower than this natural width render inside a centered phone frame (matches prototype).
const PHONE_MAX_NATURAL_WIDTH: u32 = 500;
const BOUNDS_EPSILON: f32 = 0.5;

impl StandaloneSession {
    /// Creates a session over `neighbors` starting at `index` (clamped to bounds).
    pub fn new(neighbors: Vec<SavedBoardSummary>, index: usize) -> Self {
        let clamped = if neighbors.is_empty() {
            0
        } else {
            index.min(neighbors.len() - 1)
        };
        Self {
            neighbors,
            index: clamped,
            refresh: StandaloneRefreshStatus::Idle,
            page_ready: false,
            last_bounds: None,
        }
    }

    pub fn current(&self) -> Option<&SavedBoardSummary> {
        self.neighbors.get(self.index)
    }

    pub fn current_id(&self) -> Option<&str> {
        self.current().map(|b| b.id.as_str())
    }

    pub fn index(&self) -> usize {
        self.index
    }

    pub fn len(&self) -> usize {
        self.neighbors.len()
    }

    pub fn is_empty(&self) -> bool {
        self.neighbors.is_empty()
    }

    pub fn can_prev(&self) -> bool {
        self.index > 0
    }

    pub fn can_next(&self) -> bool {
        self.index + 1 < self.neighbors.len()
    }

    pub fn prev_board(&self) -> Option<&SavedBoardSummary> {
        self.index
            .checked_sub(1)
            .and_then(|i| self.neighbors.get(i))
    }

    pub fn next_board(&self) -> Option<&SavedBoardSummary> {
        self.neighbors.get(self.index + 1)
    }

    pub fn refresh_status(&self) -> &StandaloneRefreshStatus {
        &self.refresh
    }

    pub fn page_ready(&self) -> bool {
        self.page_ready
    }

    pub fn set_page_ready(&mut self, ready: bool) {
        self.page_ready = ready;
    }

    /// Moves to `index + delta`; returns the new board's `(id, index)` when navigation occurred.
    pub fn step(&mut self, delta: isize) -> Option<(String, usize)> {
        let target = self.index as isize + delta;
        if target < 0 || target as usize >= self.neighbors.len() {
            return None;
        }
        self.jump(target as usize)
    }

    /// Jumps directly to `target` if valid and different from the current board.
    pub fn jump(&mut self, target: usize) -> Option<(String, usize)> {
        if target >= self.neighbors.len() || target == self.index {
            return None;
        }
        self.index = target;
        self.refresh = StandaloneRefreshStatus::Idle;
        self.page_ready = false;
        self.last_bounds = None;
        self.neighbors.get(target).map(|b| (b.id.clone(), target))
    }

    /// Updates a board's metadata in place (e.g. after storage refreshes `data_at_unix`).
    pub fn upsert_board(&mut self, board: SavedBoardSummary) -> bool {
        if let Some(existing) = self.neighbors.iter_mut().find(|b| b.id == board.id) {
            *existing = board;
            true
        } else {
            false
        }
    }

    /// Marks the active board as currently refreshing.
    pub fn begin_refresh(&mut self) {
        self.refresh = StandaloneRefreshStatus::Refreshing;
    }

    /// Completes a refresh for `id` with an optional new `data_at_unix`.
    pub fn mark_refreshed(&mut self, id: &str, data_at_unix: Option<i64>) -> bool {
        let Some(board) = self.neighbors.iter_mut().find(|b| b.id == id) else {
            return false;
        };
        if let Some(ts) = data_at_unix {
            board.data_at_unix = Some(ts);
        }
        if self.current_id() == Some(id) {
            self.refresh = StandaloneRefreshStatus::Fresh;
        }
        true
    }

    pub fn mark_refresh_failed(&mut self, id: &str, reason: String) {
        if self.current_id() == Some(id) {
            self.refresh = StandaloneRefreshStatus::Failed(reason);
        }
    }

    pub fn clear_refresh_status(&mut self) {
        self.refresh = StandaloneRefreshStatus::Idle;
    }

    /// Whether the active board is a narrow phone layout (`aspect_size.0 < 500`).
    pub fn is_phone_layout(&self) -> bool {
        self.current()
            .and_then(|b| b.aspect_size)
            .is_some_and(|(w, _)| w > 0 && w < PHONE_MAX_NATURAL_WIDTH)
    }

    /// Whether the active board can be refreshed (has a `data_at_unix` timestamp).
    pub fn can_refresh(&self) -> bool {
        self.current().is_some_and(|b| b.data_at_unix.is_some())
    }

    /// Preferred default chat target for refreshing the current board.
    pub fn default_refresh_target(&self) -> StandaloneChatTarget {
        if self
            .current()
            .and_then(|b| b.chat_title.as_deref())
            .is_some_and(|s| !s.is_empty())
        {
            StandaloneChatTarget::BoardChat
        } else {
            StandaloneChatTarget::NewChat
        }
    }

    /// Records stage bounds and returns `Some(bounds)` only when changed beyond epsilon.
    pub fn record_bounds(&mut self, next: StandalonePageBounds) -> Option<StandalonePageBounds> {
        let unchanged = self.last_bounds.is_some_and(|prev| {
            prev.phone_frame == next.phone_frame
                && prev.visible == next.visible
                && (prev.x - next.x).abs() < BOUNDS_EPSILON
                && (prev.y - next.y).abs() < BOUNDS_EPSILON
                && (prev.width - next.width).abs() < BOUNDS_EPSILON
                && (prev.height - next.height).abs() < BOUNDS_EPSILON
        });
        if unchanged {
            return None;
        }
        self.last_bounds = Some(next);
        Some(next)
    }
}

/// Computes the fitted phone frame dimensions `(width, height)` inside a stage viewport.
pub fn fit_phone_frame(aspect: (u32, u32), stage_w: f32, stage_h: f32) -> (f32, f32) {
    let sw = aspect.0.max(1) as f32;
    let sh = aspect.1.max(1) as f32;
    let avail_w = (stage_w - 48.).max(180.);
    let avail_h = (stage_h - 36.).max(220.);
    let scale = (avail_w / sw).min(avail_h / sh).min(1.);
    ((sw * scale).round(), (sh * scale).round())
}

/// Builds a clear, deterministic refresh request prompt handed to the host chat for `board`.
pub fn build_refresh_prompt(board: &SavedBoardSummary) -> String {
    format!("Refresh data for board “{}”", board.title)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn board(id: &str, title: &str, data: Option<i64>, chat: Option<&str>) -> SavedBoardSummary {
        let mut b = SavedBoardSummary::new(id, title, None, "flux", 1_000, data, "", None);
        if let Some(chat) = chat {
            b = b.with_chat_title(chat);
        }
        b
    }

    #[test]
    fn neighbor_navigation_clamps_resets_refresh_and_page_ready() {
        let mut session = StandaloneSession::new(
            vec![
                board("a", "First", Some(900), Some("Chat A")),
                board("b", "Second", None, None),
                board("c", "Third", Some(800), None),
            ],
            0,
        );
        assert!(!session.can_prev());
        assert!(session.can_next());
        assert_eq!(
            session.default_refresh_target(),
            StandaloneChatTarget::BoardChat
        );

        session.begin_refresh();
        session.set_page_ready(true);
        assert_eq!(session.step(-1), None);

        assert_eq!(session.step(1), Some(("b".into(), 1)));
        assert_eq!(session.refresh_status(), &StandaloneRefreshStatus::Idle);
        assert!(!session.page_ready());
        assert!(!session.can_refresh());
        assert_eq!(
            session.default_refresh_target(),
            StandaloneChatTarget::NewChat
        );

        assert_eq!(session.jump(2), Some(("c".into(), 2)));
        assert!(!session.can_next());
        assert!(session.mark_refreshed("c", Some(1_200)));
        assert_eq!(session.refresh_status(), &StandaloneRefreshStatus::Fresh);
        assert_eq!(session.current().unwrap().data_at_unix, Some(1_200));
    }

    #[test]
    fn phone_frame_fits_and_bounds_deduplicate() {
        let (w, h) = fit_phone_frame((390, 760), 1000., 600.);
        assert!(h <= 564. && w < h);
        let mut session = StandaloneSession::new(
            vec![board("p", "Phone", None, None).with_aspect_size(390, 760)],
            0,
        );
        assert!(session.is_phone_layout());

        let rect = StandalonePageBounds {
            x: 10.,
            y: 44.,
            width: 800.,
            height: 600.,
            phone_frame: true,
            visible: true,
        };
        assert_eq!(session.record_bounds(rect), Some(rect));
        assert_eq!(session.record_bounds(rect), None);
        let hidden = StandalonePageBounds {
            visible: false,
            ..rect
        };
        assert_eq!(session.record_bounds(hidden), Some(hidden));
    }
}
