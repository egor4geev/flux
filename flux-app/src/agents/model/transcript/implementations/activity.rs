use crate::agents::model::transcript::{first_line, tool_display_name};
use crate::i18n::{tr, trf};
use flux_agent::{Activity, Session};

/// What Claude does, and the tokens to show next to it.
pub(in crate::agents) fn activity_label(
    activity: &Activity,
    model: &Session,
) -> (String, Option<u64>) {
    match activity {
        Activity::Thinking { tokens } => (tr("Thinking…").to_string(), Some(*tokens)),
        Activity::Responding => (tr("Writing…").to_string(), None),
        Activity::Tool(name) if name == "Generating image" => (tr("Generating…").into(), None),
        // One line: the status row has the height of one, and a script would run under the box.
        // The template ends with its own "…": a name cut short ("ls …") doesn't add another.
        Activity::Tool(name) => {
            let name = first_line(name);
            let name = name.trim_end_matches('…').trim_end();
            (trf("Running {0}…", &[&tool_display_name(name)]), None)
        }
        Activity::Compacting => (tr("Compacting the conversation…").to_string(), None),
        Activity::Retrying { attempt, max } => {
            (trf("Retrying ({0} of {1})…", &[attempt, max]), None)
        }
        Activity::Requesting => {
            let label = if model.pending.is_empty() {
                tr("Working…")
            } else {
                tr("Waiting for your answer")
            };
            (label.to_string(), None)
        }
    }
}

#[test]
fn only_thinking_reports_live_tokens() {
    let model = Session::new(flux_agent::AgentId::from("claude"), Default::default());
    assert_eq!(
        activity_label(&Activity::Thinking { tokens: 42 }, &model).1,
        Some(42)
    );
    assert_eq!(activity_label(&Activity::Responding, &model).1, None);
}
