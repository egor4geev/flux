//! How the last turn of a conversation ended.

use flux_agent::{Entry, EntryKind, Notice, TurnSummary};

use crate::model::transcript::stopped;

/// Whether the last turn ended with an error. One that was stopped didn't fail.
pub(crate) fn turn_failed(entries: &[Entry]) -> bool {
    last_turn_end(entries).is_some_and(|(summary, stopped)| summary.is_error && !stopped)
}

/// Whether the last turn was stopped (Stop, Esc) before its end.
pub(crate) fn turn_stopped(entries: &[Entry]) -> bool {
    last_turn_end(entries).is_some_and(|(_, stopped)| stopped)
}

/// The end of the last turn, and whether the turn was stopped: its end says so, or (an agent that
/// gives no reason) the note of the stop stands in the turn.
fn last_turn_end(entries: &[Entry]) -> Option<(&TurnSummary, bool)> {
    let end = entries
        .iter()
        .rposition(|entry| matches!(entry.kind, EntryKind::TurnEnd(_)))?;
    let EntryKind::TurnEnd(summary) = &entries[end].kind else {
        return None;
    };
    let noted = entries[..end]
        .iter()
        .rev()
        .take_while(|entry| !matches!(entry.kind, EntryKind::TurnEnd(_)))
        .any(|entry| matches!(entry.kind, EntryKind::Notice(Notice::Interrupted)));
    Some((summary, noted || stopped(summary)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn end(is_error: bool, reason: Option<&str>) -> EntryKind {
        EntryKind::TurnEnd(TurnSummary {
            duration: std::time::Duration::from_secs(2),
            cost_usd: 0.,
            is_error,
            reason: reason.map(str::to_string),
            errors: Vec::new(),
            new_lsp_errors: None,
        })
    }

    /// Whether the last turn failed, and whether it was stopped.
    fn outcome(kinds: Vec<EntryKind>) -> (bool, bool) {
        let entry = |(id, kind)| Entry { id, kind };
        let entries: Vec<Entry> = (1..).zip(kinds).map(entry).collect();
        (turn_failed(&entries), turn_stopped(&entries))
    }

    #[test]
    fn a_stopped_turn_is_not_a_failure() {
        let note = || EntryKind::Notice(Notice::Interrupted);
        assert_eq!(outcome(vec![]), (false, false));
        assert_eq!(outcome(vec![end(false, None)]), (false, false));
        // The agent says why, or only the note of the stop does.
        let aborted = end(true, Some("aborted_streaming"));
        assert_eq!(outcome(vec![aborted]), (false, true));
        assert_eq!(outcome(vec![note(), end(true, None)]), (false, true));
        // A real error after a turn that was stopped is an error.
        let later = vec![note(), end(true, None), end(true, Some("api_error"))];
        assert_eq!(outcome(later), (true, false));
    }
}
