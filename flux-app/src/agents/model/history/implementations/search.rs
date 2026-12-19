use flux_agent::SavedSession;

/// What the search matches: the title, then the first prompt when it says more.
pub(in crate::agents) fn haystack(session: &SavedSession) -> String {
    match shown_prompt(session) {
        Some(prompt) => format!("{}{PROMPT_SEPARATOR}{prompt}", session.title),
        None => session.title.clone(),
    }
}

/// Between the title and the prompt in the searched text: the matched positions after it belong
/// to the prompt.
const PROMPT_SEPARATOR: &str = "  ";

/// The matched positions of [`haystack`] → those of the title and those of the prompt.
pub(in crate::agents) fn split_positions(
    session: &SavedSession,
    positions: &[usize],
) -> (Vec<usize>, Vec<usize>) {
    let title = session.title.chars().count();
    let prompt_start = title + PROMPT_SEPARATOR.chars().count();
    let in_title = positions.iter().copied().filter(|&at| at < title).collect();
    let in_prompt = positions
        .iter()
        .filter_map(|&at| at.checked_sub(prompt_start))
        .collect();
    (in_title, in_prompt)
}

/// The first prompt, on one line, unless the title is already made of it (a session without a
/// title of its own).
pub(in crate::agents) fn shown_prompt(session: &SavedSession) -> Option<String> {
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
    use flux_search::match_list;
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

    #[test]
    fn matched_positions_split_between_the_title_and_the_prompt() {
        let session = saved("Fix", Some("auth fails"));
        assert_eq!(haystack(&session), "Fix  auth fails");
        // "F", then "a" of "auth" (index 5 of the haystack = 0 of the prompt).
        assert_eq!(split_positions(&session, &[0, 5, 6]), (vec![0], vec![0, 1]));
        let found = match_list("auth", &[haystack(&session)]);
        assert_eq!(found.len(), 1);
    }
}
