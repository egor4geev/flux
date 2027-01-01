use crate::model::transcript::{first_line, last_run_step, running_phrase};
use flux_agent::{Activity, Session, ToolState};
use flux_base::i18n::{tr, trf};

/// What Claude does, and the tokens to show next to it.
pub(crate) fn activity_label(activity: &Activity, model: &Session) -> (String, Option<u64>) {
    match activity {
        Activity::Thinking { tokens } => (tr("Thinking…").to_string(), Some(*tokens)),
        Activity::Responding => (tr("Writing…").to_string(), None),
        Activity::Tool(name) if name == "Generating image" => (tr("Generating…").into(), None),
        // One line: the status row has the height of one, and a script would run under the box.
        // The template ends with its own "…": a name cut short ("ls …") doesn't add another.
        Activity::Tool(name) => {
            // Once allowed, the agent names the call by its card: "Server".
            let running = last_run_step(&model.entries)
                .filter(|step| matches!(step.state, ToolState::Running));
            let name = running.map_or(name, |step| &step.name);
            let name = first_line(name);
            let name = name.trim_end_matches('…').trim_end();
            (running_phrase(name), None)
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

#[cfg(test)]
mod tests {
    use super::*;
    use flux_agent::AgentId;

    #[test]
    fn only_thinking_reports_live_tokens() {
        let model = Session::new(AgentId::from("claude"), Default::default());
        assert_eq!(
            activity_label(&Activity::Thinking { tokens: 42 }, &model).1,
            Some(42)
        );
        assert_eq!(activity_label(&Activity::Responding, &model).1, None);
    }

    #[test]
    fn all_activity_variants_produce_complete_single_line_labels() {
        let model = Session::new(AgentId::from("claude"), Default::default());
        for (activity, expected) in [
            (Activity::Requesting, tr("Working…").to_string()),
            (
                Activity::Thinking { tokens: 0 },
                tr("Thinking…").to_string(),
            ),
            (Activity::Responding, tr("Writing…").to_string()),
            (
                Activity::Tool("Generating image".into()),
                tr("Generating…").to_string(),
            ),
            (
                Activity::Tool("Bash\nline 2".into()),
                trf("Running {0}…", &[&"Bash"]),
            ),
            (
                Activity::Compacting,
                tr("Compacting the conversation…").to_string(),
            ),
            (
                Activity::Retrying { attempt: 2, max: 3 },
                trf("Retrying ({0} of {1})…", &[&2, &3]),
            ),
        ] {
            let (label, _) = activity_label(&activity, &model);
            assert_eq!(label, expected);
            assert!(!label.contains('\n'));
        }
    }
}
