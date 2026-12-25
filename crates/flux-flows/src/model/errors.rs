//! The errors of a run in the user's language. The engine and the hosts of its steps write them in English: they go
//! to the logs and to the agents. A step's card and the flow's settings show them translated by the patterns they are
//! written with. An agent's or a plugin's own error, and any text no pattern knows, is shown as it is.

use flux_base::i18n::{tr, trf, trn};

/// `error` of a step or of a flow as the user reads it.
pub(crate) fn localized_error(error: &str) -> String {
    localize(error.trim()).unwrap_or_else(|| error.to_string())
}

fn localize(error: &str) -> Option<String> {
    if let Some(limit) = time_limit(error, "Agent run timed out after ") {
        return Some(trf(
            "The agent didn’t finish in time. The limit is {0}.",
            &[&limit],
        ));
    }
    if let Some(limit) = time_limit(error, "Project check timed out after ") {
        return Some(trf(
            "The project check didn’t finish in time. The limit is {0}.",
            &[&limit],
        ));
    }
    if let Some(folder) = error.strip_prefix("Project folder does not exist: ") {
        return Some(trf("The project’s folder doesn’t exist: {0}", &[&folder]));
    }
    if let Some(cause) = error.strip_prefix("Failed to start check command: ") {
        return Some(trf("Couldn’t start the check’s command: {0}", &[&cause]));
    }
    if let Some(cause) = error.strip_prefix("Failed while waiting for check command: ") {
        return Some(trf("The check’s command was lost: {0}", &[&cause]));
    }
    if error.starts_with("approval '") && error.ends_with("' has expired") {
        return Some(tr("The time to approve has run out.").to_string());
    }
    let text = match error {
        "Automation run cancelled." | "Project check cancelled." => tr("The run was stopped."),
        "Agent run aborted before producing a response." => {
            tr("The agent stopped before it answered.")
        }
        "Plugin tool timed out." | "Timed out dispatching plugin tool call." => {
            tr("The plugin didn’t answer in time.")
        }
        "Flux is shutting down." => tr("Flux is closing."),
        "Git worktree requires a project or project group scope." => {
            tr("A Git worktree needs a project: choose one in the flow’s settings.")
        }
        "Project check command cannot be empty." => tr("The check has no command."),
        "flow graph contains a cycle" => {
            tr("The flow has a cycle: its wires come back to the same block.")
        }
        "kill switch is active" => tr("Automations are stopped by “Stop All”."),
        _ => return None,
    };
    Some(text.to_string())
}

/// The limit out of «<prefix>300 seconds.»: «5 minutes».
fn time_limit(error: &str, prefix: &str) -> Option<String> {
    let seconds: usize = error
        .strip_prefix(prefix)?
        .strip_suffix(" seconds.")?
        .parse()
        .ok()?;
    Some(match seconds % 60 {
        0 if seconds > 0 => trn(seconds / 60, "{n} minute", "{n} minutes"),
        _ => trn(seconds, "{n} second", "{n} seconds"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_flux_wrote_is_translated_and_the_rest_stays() {
        assert_eq!(
            localized_error("Agent run timed out after 300 seconds."),
            "The agent didn’t finish in time. The limit is 5 minutes."
        );
        assert_eq!(
            localized_error("Project check timed out after 90 seconds."),
            "The project check didn’t finish in time. The limit is 90 seconds."
        );
        assert_eq!(
            localized_error("Project folder does not exist: /tmp/gone"),
            "The project’s folder doesn’t exist: /tmp/gone"
        );
        assert_eq!(
            localized_error("approval 'a-1' has expired"),
            "The time to approve has run out."
        );
        // An agent's own words, a wrong number, a new text.
        for text in [
            "API Error: 529 Overloaded",
            "Agent run timed out after a while.",
            "approval 'a-1' is gone",
        ] {
            assert_eq!(localized_error(text), text);
        }
    }

    /// The texts are matched word by word: a new wording of the engine or of a host comes here too.
    #[test]
    fn the_engine_still_writes_these_words() {
        assert_eq!(
            localized_error(&flux_flow::ValidationError::CycleDetected.to_string()),
            "The flow has a cycle: its wires come back to the same block."
        );
        let hosts = [
            include_str!("../services/host/implementations/flow_agent_runner.rs"),
            include_str!("../services/host/implementations/flow_flux_ops.rs"),
            include_str!("../services/host/implementations/flow_plugin_tool_caller.rs"),
            include_str!("../services/host/implementations/project_check.rs"),
        ]
        .concat();
        for text in [
            "Agent run timed out after {} seconds.",
            "Project check timed out after {} seconds.",
            "Project folder does not exist: {}",
            "Failed to start check command: {err}",
            "Failed while waiting for check command: {err}",
            "Automation run cancelled.",
            "Project check cancelled.",
            "Agent run aborted before producing a response.",
            "Plugin tool timed out.",
            "Timed out dispatching plugin tool call.",
            "Flux is shutting down.",
            "Project check command cannot be empty.",
            "Git worktree requires a project or project group scope.",
        ] {
            assert!(hosts.contains(text), "{text}");
        }
    }
}
