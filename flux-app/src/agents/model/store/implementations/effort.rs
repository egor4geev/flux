/// The effort of a session when Settings → Agents sets none (the author's call, 2026-12-03). A
/// model without effort levels ignores it (checked with Claude Code 2.1.292 and Haiku 4.5).
pub(crate) const DEFAULT_EFFORT: &str = "high";

/// A session's effort: the one in Settings → Agents, else [`DEFAULT_EFFORT`].
pub(in crate::agents::model::store) fn session_effort(configured: Option<&str>) -> String {
    configured.unwrap_or(DEFAULT_EFFORT).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_session_without_an_effort_in_the_settings_thinks_high() {
        assert_eq!(session_effort(None), "high");
        assert_eq!(session_effort(Some("max")), "max");
    }
}
