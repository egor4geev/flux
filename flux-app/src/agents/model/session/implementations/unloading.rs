use std::time::Duration;

use crate::agents::model::session::UnloadFacts;

/// A chat out of sight this long, its agent idle and waiting for nothing, lets its conversation
/// go from memory ([`ClaudeSession::unload`](crate::agents::session::ClaudeSession::unload)).
pub(crate) const UNLOAD_AFTER: Duration = Duration::from_secs(30 * 60);

/// [`UNLOAD_AFTER`], or seconds from `FLUX_CHAT_UNLOAD_SECS` in a scenario build.
pub(crate) fn unload_after() -> Duration {
    #[cfg(feature = "scenario")]
    if let Some(secs) = std::env::var("FLUX_CHAT_UNLOAD_SECS")
        .ok()
        .and_then(|secs| secs.trim().parse::<u64>().ok())
    {
        return Duration::from_secs(secs);
    }
    UNLOAD_AFTER
}

/// A conversation goes from memory only when reading it back loses nothing a restart wouldn't:
/// nothing runs, nothing asks, nothing waits, and the agent saved it.
pub(in crate::agents::model::session) fn may_unload(facts: UnloadFacts) -> bool {
    facts.in_memory
        && !facts.read_failed
        && facts.saved
        && !facts.special
        && facts.idle
        && !facts.pending
        && !facts.background
        && !facts.busy
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_an_idle_saved_session_waiting_for_nothing_unloads() {
        let quiet = UnloadFacts {
            in_memory: true,
            saved: true,
            idle: true,
            ..UnloadFacts::default()
        };
        assert!(may_unload(quiet));
        let blocked = [
            UnloadFacts {
                in_memory: false,
                ..quiet
            },
            UnloadFacts {
                read_failed: true,
                ..quiet
            },
            UnloadFacts {
                saved: false,
                ..quiet
            },
            UnloadFacts {
                special: true,
                ..quiet
            },
            UnloadFacts {
                idle: false,
                ..quiet
            },
            UnloadFacts {
                pending: true,
                ..quiet
            },
            UnloadFacts {
                background: true,
                ..quiet
            },
            UnloadFacts {
                busy: true,
                ..quiet
            },
        ];
        for facts in blocked {
            assert!(!may_unload(facts), "{facts:?}");
        }
    }
}
