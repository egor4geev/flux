use flux_agent::SavedSession;

/// The first prompt, on one line, unless the title is already made of it (a session without a
/// title of its own).
pub(crate) fn shown_prompt(session: &SavedSession) -> Option<String> {
    let prompt = session.prompt.as_deref()?;
    let line = prompt.split_whitespace().collect::<Vec<_>>().join(" ");
    if line.is_empty() {
        return None;
    }
    let title = session.title.trim_end_matches('…').trim_end();
    if line == session.title || (session.title.ends_with('…') && line.starts_with(title)) {
        return None;
    }
    Some(line)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::time::UNIX_EPOCH;

    fn saved(title: &str, prompt: Option<&str>) -> SavedSession {
        SavedSession {
            id: "id".into(),
            agent_id: flux_agent::AgentId::from("claude"),
            title: title.into(),
            prompt: prompt.map(str::to_string),
            branch: None,
            modified: UNIX_EPOCH,
            size: Some(0),
            path: Some(PathBuf::from("/p/id.jsonl")),
        }
    }

    #[test]
    fn the_prompt_shows_when_it_says_more_than_the_title() {
        assert_eq!(
            shown_prompt(&saved(
                "Fix the login flow",
                Some("the login  fails\nwhen…")
            )),
            Some("the login fails when…".to_string())
        );
        // A title made of the prompt.
        assert_eq!(
            shown_prompt(&saved("explain main.rs", Some("explain main.rs"))),
            None
        );
        assert_eq!(
            shown_prompt(&saved(
                "a very long prompt cut…",
                Some("a very long prompt cut at eighty characters")
            )),
            None
        );
        assert_eq!(shown_prompt(&saved("Title", None)), None);
    }
}
