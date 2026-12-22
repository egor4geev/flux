use crate::model::FlowId;
use crate::model::guards::{GuardReject, GuardTracker, TargetGuardState};

impl GuardTracker {
    fn key(flow_id: &FlowId, context_key: &str) -> String {
        format!("{}\u{0000}{}", flow_id.as_str(), context_key)
    }

    pub fn get(&self, flow_id: &FlowId, context_key: &str) -> Option<&TargetGuardState> {
        self.targets.get(&Self::key(flow_id, context_key))
    }

    /// Checks whether `cooldown_secs` or `max_streak` currently blocks `(flow_id, context_key)`.
    pub fn check_limits(
        &self,
        flow_id: &FlowId,
        context_key: &str,
        cooldown_secs: u64,
        max_streak: u32,
        now_unix: u64,
    ) -> Result<(), GuardReject> {
        let Some(state) = self.get(flow_id, context_key) else {
            return Ok(());
        };
        if max_streak > 0 && state.consecutive_streak >= max_streak {
            return Err(GuardReject::MaxStreakReached {
                streak: state.consecutive_streak,
                limit: max_streak,
            });
        }
        if cooldown_secs > 0
            && let Some(last) = state.last_run_unix
        {
            let elapsed = now_unix.saturating_sub(last);
            if elapsed < cooldown_secs {
                return Err(GuardReject::CooldownActive {
                    remaining_secs: cooldown_secs - elapsed,
                });
            }
        }
        Ok(())
    }

    /// Records a completed automated action on `(flow_id, context_key)`.
    pub fn record_action(&mut self, flow_id: &FlowId, context_key: &str, now_unix: u64) {
        let entry = self
            .targets
            .entry(Self::key(flow_id, context_key))
            .or_default();
        entry.last_run_unix = Some(now_unix);
        entry.consecutive_streak = entry.consecutive_streak.saturating_add(1);
    }

    /// Resets the consecutive streak (e.g. when a human replies in the chat/task or user resets it).
    pub fn reset_streak(&mut self, flow_id: &FlowId, context_key: &str) {
        if let Some(entry) = self.targets.get_mut(&Self::key(flow_id, context_key)) {
            entry.consecutive_streak = 0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cooldown_and_streak_track_and_reset() {
        let mut tracker = GuardTracker::default();
        let flow = FlowId::from("tg");
        assert!(tracker.check_limits(&flow, "chat-1", 180, 3, 1000).is_ok());

        tracker.record_action(&flow, "chat-1", 1000);
        assert_eq!(
            tracker.check_limits(&flow, "chat-1", 180, 3, 1050),
            Err(GuardReject::CooldownActive {
                remaining_secs: 130
            })
        );
        assert!(tracker.check_limits(&flow, "chat-1", 180, 3, 1180).is_ok());

        tracker.record_action(&flow, "chat-1", 1200);
        tracker.record_action(&flow, "chat-1", 1400);
        assert_eq!(
            tracker.check_limits(&flow, "chat-1", 180, 3, 2000),
            Err(GuardReject::MaxStreakReached {
                streak: 3,
                limit: 3
            })
        );

        // Other chats are unaffected.
        assert!(tracker.check_limits(&flow, "chat-2", 180, 3, 2000).is_ok());

        // Resetting streak lifts the block.
        tracker.reset_streak(&flow, "chat-1");
        assert!(tracker.check_limits(&flow, "chat-1", 180, 3, 2000).is_ok());
    }
}
