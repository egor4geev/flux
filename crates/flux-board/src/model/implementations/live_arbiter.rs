use crate::LiveBoardArbiter;
use crate::api::SurfaceKey;

impl LiveBoardArbiter {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn active(&self) -> Option<&SurfaceKey> {
        self.active.as_ref()
    }

    /// Claims the single live web page for `key`. Returns the evicted owner if another chat or
    /// board previously held the live page so the workspace can snapshot and detach it.
    pub fn claim(&mut self, key: SurfaceKey) -> Option<SurfaceKey> {
        if self.active.as_ref() == Some(&key) {
            return None;
        }
        self.active.replace(key)
    }

    /// Releases ownership if currently held by `session_id`.
    pub fn release_session(&mut self, session_id: &str) -> Option<SurfaceKey> {
        if self
            .active
            .as_ref()
            .is_some_and(|key| key.session_id == session_id)
        {
            self.active.take()
        } else {
            None
        }
    }

    /// Releases ownership unconditionally (e.g. when a modal covers the window).
    pub fn clear(&mut self) -> Option<SurfaceKey> {
        self.active.take()
    }

    pub fn is_live(&self, session_id: &str, board_id: &str, revision: u64) -> bool {
        self.active.as_ref().is_some_and(|key| {
            key.session_id == session_id && key.board_id == board_id && key.revision == revision
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(session: &str, board: &str, rev: u64) -> SurfaceKey {
        SurfaceKey {
            session_id: session.into(),
            board_id: board.into(),
            revision: rev,
        }
    }

    #[test]
    fn only_one_live_board_exists_across_chats() {
        let mut arbiter = LiveBoardArbiter::new();
        assert!(arbiter.claim(key("chat-1", "release", 1)).is_none());
        assert!(arbiter.is_live("chat-1", "release", 1));

        // Claiming from another tab evicts the first one.
        let evicted = arbiter.claim(key("chat-2", "plan", 3));
        assert_eq!(evicted, Some(key("chat-1", "release", 1)));
        assert!(!arbiter.is_live("chat-1", "release", 1));
        assert!(arbiter.is_live("chat-2", "plan", 3));

        // Releasing a non-owner is a no-op.
        assert!(arbiter.release_session("chat-1").is_none());
        assert_eq!(
            arbiter.release_session("chat-2"),
            Some(key("chat-2", "plan", 3))
        );
        assert!(arbiter.active().is_none());
    }
}
