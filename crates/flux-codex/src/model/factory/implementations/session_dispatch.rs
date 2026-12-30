//! A live session's commands to Codex: renames, the server's own requests and the refresh of
//! the usage limits. Prompts are in `turn_dispatch.rs`.

use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use flux_agent::factory::AgentEvent;
use futures::channel::mpsc as async_mpsc;
use serde_json::Value;

use crate::model::factory::ConnectionState;
use crate::process::{AppServerProcess, lock};
use crate::protocol::{parse_rate_limits, rate_limits_read_params, thread_name_set_params};
use crate::translate::RequestAction;

const LIMITS_COOLDOWN: Duration = Duration::from_secs(15);

/// The longest name a first prompt gives a chat, in characters.
const PROMPT_TITLE_CHARS: usize = 100;

/// A chat's name from its first prompt: the prompt's first non-empty line, at most
/// [`PROMPT_TITLE_CHARS`] characters.
pub(in crate::model::factory) fn prompt_title(text: &str) -> Option<String> {
    let line = text.lines().map(str::trim).find(|line| !line.is_empty())?;
    if line.chars().count() <= PROMPT_TITLE_CHARS {
        return Some(line.to_string());
    }
    let cut: String = line.chars().take(PROMPT_TITLE_CHARS).collect();
    Some(format!("{}…", cut.trim_end()))
}

pub(in crate::model::factory) fn dispatch_rename(
    process: &Arc<AppServerProcess>,
    events_tx: &async_mpsc::UnboundedSender<AgentEvent>,
    thread_id: String,
    title: String,
) {
    let process = process.clone();
    let events_tx = events_tx.clone();
    let _ = thread::Builder::new()
        .name("codex-rename".into())
        .spawn(move || {
            if let Ok(Ok(_)) = process.request_sync(
                "thread/name/set",
                thread_name_set_params(&thread_id, &title),
                Duration::from_secs(10),
            ) {
                let _ = events_tx.unbounded_send(AgentEvent::TitleUpdated(title));
            }
        });
}

pub(in crate::model::factory) fn handle_server_request(
    process: &Arc<AppServerProcess>,
    state: &Arc<Mutex<ConnectionState>>,
    events_tx: &async_mpsc::UnboundedSender<AgentEvent>,
    id: Value,
    method: &str,
    params: &Value,
) {
    let known = matches!(
        method,
        "item/fileChange/requestApproval"
            | "item/commandExecution/requestApproval"
            | "item/permissions/requestApproval"
            | "item/tool/requestUserInput"
            | "mcpServer/elicitation/request"
    );
    if !known {
        let _ = process.respond_error(&id, -32601, &format!("Unsupported method: {method}"));
        return;
    }
    let action = lock(state).translator.translate_request(id, method, params);
    match action {
        RequestAction::AutoRespond { rpc_id, result } => {
            let _ = process.respond(&rpc_id, result);
        }
        RequestAction::EmitEvents(events) => {
            for ev in events {
                let _ = events_tx.unbounded_send(ev);
            }
        }
    }
}

pub(in crate::model::factory) fn spawn_limits_fetch(
    process: Arc<AppServerProcess>,
    state: Arc<Mutex<ConnectionState>>,
    events_tx: async_mpsc::UnboundedSender<AgentEvent>,
    force: bool,
) {
    {
        let mut guard = lock(&state);
        if !force
            && guard
                .last_limits_fetch
                .is_some_and(|at| at.elapsed() < LIMITS_COOLDOWN)
        {
            return;
        }
        guard.last_limits_fetch = Some(Instant::now());
    }
    let _ = thread::Builder::new()
        .name("codex-limits".into())
        .spawn(move || {
            if let Ok(Ok(val)) = process.request_sync(
                "account/rateLimits/read",
                rate_limits_read_params(),
                Duration::from_secs(15),
            ) && let Some(limits) = parse_rate_limits(&val)
            {
                let _ = events_tx.unbounded_send(AgentEvent::LimitsUpdated(limits));
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_prompt_names_a_chat_by_its_first_line() {
        assert_eq!(
            prompt_title("  \n Fix the login bug\nDetails…"),
            Some("Fix the login bug".into())
        );
        assert_eq!(prompt_title(" \n\t"), None);
        let long = "слово ".repeat(40);
        let title = prompt_title(&long).unwrap();
        assert!(title.ends_with('…'));
        assert_eq!(title.chars().count(), PROMPT_TITLE_CHARS + 1);
    }
}
