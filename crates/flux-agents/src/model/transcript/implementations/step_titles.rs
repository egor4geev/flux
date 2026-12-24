use flux_agent::{ToolCall, ToolEntry};
use gpui::SharedString;

use crate::model::transcript::tool_summary;
use flux_base::i18n::tr;

/// What a step did, in words: "Ran", "Read", "Searched for"; while it runs — what it does.
pub(crate) fn step_title(tool: &ToolEntry, running: bool) -> SharedString {
    let title = match (&tool.call, running) {
        (ToolCall::Command { .. }, true) => tr("Is running"),
        (ToolCall::Command { .. }, false) => tr("Ran"),
        (ToolCall::Read { .. }, true) => tr("Reads"),
        (ToolCall::Read { .. }, false) => tr("Has read"),
        (ToolCall::Search { .. } | ToolCall::Glob { .. }, true) => tr("Searches for"),
        (ToolCall::Search { .. } | ToolCall::Glob { .. }, false) => tr("Searched for"),
        (ToolCall::WebSearch { .. }, true) => tr("Searches the web"),
        (ToolCall::WebSearch { .. }, false) => tr("Searched the web"),
        (ToolCall::WebFetch { .. }, true) => tr("Opens the page"),
        (ToolCall::WebFetch { .. }, false) => tr("Opened the page"),
        (ToolCall::Skill { .. }, _) => tr("Used the skill"),
        _ => return tool_summary(tool, std::path::Path::new(""), &[]).title,
    };
    title.into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_step_says_what_it_does_and_then_what_it_did() {
        let mut tool = ToolEntry {
            started: std::time::Instant::now(),
            tool_use_id: "t".into(),
            name: "Bash".into(),
            call: ToolCall::Command {
                command: "ls".into(),
                description: None,
                background: false,
            },
            input: serde_json::Value::Null,
            state: flux_agent::ToolState::Done,
            result: None,
            children: Vec::new(),
            task: None,
        };
        assert_eq!(step_title(&tool, true), "Is running");
        assert_eq!(step_title(&tool, false), "Ran");
        tool.call = ToolCall::EnterPlanMode;
        assert_eq!(step_title(&tool, false), "Plan mode");
    }
}
