use std::cmp::Reverse;

use flux_agent::{Entry, EntryKind};

/// Shorter answers always arrive: a line like "Done." stands in many outputs by chance.
const MIN_COMPARED: usize = 200;

/// Whether one of the parent's tools has already returned all of `answer`: a command that waited
/// for the agent, a report read from its file. The lines are compared one by one, so the output may
/// number or indent them.
pub(crate) fn already_read(entries: &[Entry], answer: &str) -> bool {
    let mut lines: Vec<&str> = answer
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect();
    if lines.iter().map(|line| line.len()).sum::<usize>() < MIN_COMPARED {
        return false;
    }
    // The longest line is the rarest: most outputs are passed by after one search.
    lines.sort_by_key(|line| Reverse(line.len()));
    entries.iter().rev().any(|entry| match &entry.kind {
        EntryKind::Tool(tool) if !tool.name.ends_with("read_agent_messages") => tool
            .result
            .as_ref()
            .is_some_and(|result| lines.iter().all(|line| result.text.contains(line))),
        _ => false,
    })
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use flux_agent::{AgentEvent, AgentId, Session, ToolCall, ToolResult, ToolState};

    use super::*;

    const REPORT: &str = "## The parser is ready\n\n- **Done:** nested lists, tables, footnotes and \
        the links between them, with the tests for every case.\n- **Not checked:** documents over \
        ten megabytes and the ones with mixed line endings.\n\nThe series lies in `wt/parser`.";

    fn parent_with(output: &str) -> Session {
        let mut session = Session::new(AgentId::from("claude"), PathBuf::from("/repo"));
        session.apply_event(AgentEvent::ToolStart {
            tool_use_id: "t1".into(),
            parent: None,
            name: "Bash".into(),
            input: serde_json::json!({"command": "wait-for-agent"}),
            call: ToolCall::Command {
                command: "wait-for-agent".into(),
                description: None,
                background: false,
            },
            state: ToolState::Running,
            activity_label: None,
        });
        session.apply_event(AgentEvent::ToolUpdate {
            tool_use_id: "t1".into(),
            state: Some(ToolState::Done),
            input: None,
            call: None,
            result: Some(ToolResult {
                text: output.into(),
                is_error: false,
                images: Vec::new(),
                diffs: Vec::new(),
                structured: None,
            }),
            task: None,
        });
        session
    }

    #[test]
    fn a_report_in_an_output_is_read() {
        let plain = parent_with(&format!("agent finished at 09:17\n{REPORT}\n"));
        assert!(already_read(&plain.entries, REPORT));
        let numbered: Vec<String> = REPORT
            .lines()
            .enumerate()
            .map(|(index, line)| format!("{:>6}\t{line}", index + 1))
            .collect();
        assert!(already_read(
            &parent_with(&numbered.join("\n")).entries,
            REPORT
        ));
    }

    #[test]
    fn a_part_of_a_report_or_a_short_answer_still_arrives() {
        let half = &REPORT[..REPORT.len() / 2];
        assert!(!already_read(&parent_with(half).entries, REPORT));
        assert!(!already_read(&parent_with("Done.").entries, "Done."));
        assert!(!already_read(&[], REPORT));
    }
}
