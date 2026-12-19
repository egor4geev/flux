//! The default agent: only it speaks for Claude to plugins built for the API 0.6.

use std::sync::{Mutex, OnceLock};

// --- The default agent ---

/// The default agent's id as the app last told it ([`set_default_agent`]); `None` — not told
/// yet, or no agent is enabled.
fn default_agent() -> &'static Mutex<Option<String>> {
    static DEFAULT: OnceLock<Mutex<Option<String>>> = OnceLock::new();
    DEFAULT.get_or_init(Default::default)
}

/// The app tells which agent is the default one (`None` — no agent is enabled). A plugin built
/// for 0.6 knows one agent, "Claude": the default one, as its `limits()` and `region()` answer —
/// so the other agents' limits and country checks don't reach it as Claude's.
pub fn set_default_agent(agent: Option<&str>) {
    *default_agent().lock().unwrap() = agent.map(str::to_string);
}

/// Whether an event about `agent`'s limits or country check reaches a plugin built for 0.6.
pub(crate) fn reaches_v06(agent: &str) -> bool {
    is_default_or_unknown(agent, default_agent().lock().unwrap().as_deref())
}

/// The default agent's events only; every agent's while there is no default to tell them by.
fn is_default_or_unknown(agent: &str, default: Option<&str>) -> bool {
    default.is_none_or(|default| default == agent)
}

#[cfg(test)]
#[test]
fn only_the_default_agent_speaks_for_claude_to_0_6() {
    assert!(is_default_or_unknown("gemini", None));
    assert!(is_default_or_unknown("claude", Some("claude")));
    assert!(!is_default_or_unknown("gemini", Some("claude")));
}
