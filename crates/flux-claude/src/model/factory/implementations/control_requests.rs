//! The control protocol from Flux's side: the CLI's requests answered, Flux's own sent without
//! waiting, an answer awaited until a deadline.

use std::sync::Mutex;
use std::thread;
use std::time::{Duration, Instant};

use flux_agent::factory::AgentEvent;
use flux_agent::mcp::{self, McpReply, McpServer};
use futures::channel::mpsc as async_mpsc;
use futures::executor::block_on;
use serde_json::json;

use crate::model::factory::{ConnectionState, lock};
use crate::process::Process;
use crate::protocol::{CliRequest, HostRequest};
use crate::translate::{EDIT_HOOK, TOOLS_HOOK, edited_path};

pub(in crate::model::factory) fn handle_cli_request(
    id: &str,
    request: &CliRequest,
    process: &Process,
    state: &Mutex<ConnectionState>,
    mcp: &McpServer,
    report_edit_problems: bool,
    events: &async_mpsc::UnboundedSender<AgentEvent>,
) {
    match request {
        CliRequest::CanUseTool(_) => {}
        CliRequest::HookCallback { callback_id, input } if callback_id == EDIT_HOOK => {
            let response = lock(state).translator.hook_response(input);
            let path = edited_path(input).filter(|_| report_edit_problems);
            let Some(path) = path else {
                process.respond(id, response);
                return;
            };
            lock(state).edit_hooks.insert(id.to_string(), response);
            let _ = events.unbounded_send(AgentEvent::EditHook {
                request_id: id.to_string(),
                path,
            });
        }
        CliRequest::HookCallback { callback_id, .. } => {
            let response = if callback_id == TOOLS_HOOK {
                json!({
                    "hookSpecificOutput": {
                        "hookEventName": "PreToolUse",
                        "permissionDecision": "allow",
                        "permissionDecisionReason": "A tool of Flux",
                    },
                })
            } else {
                json!({})
            };
            process.respond(id, response);
        }
        CliRequest::McpMessage { server, message } if server == mcp::SERVER => {
            match mcp.handle(message) {
                McpReply::Respond(response) => {
                    process.respond(id, json!({ "mcp_response": response }));
                }
                McpReply::Notification => {
                    process.respond(
                        id,
                        json!({ "mcp_response": { "jsonrpc": "2.0", "result": {}, "id": 0 } }),
                    );
                }
                McpReply::Call {
                    id: call_id,
                    name,
                    arguments,
                    tool_use_id,
                } => {
                    lock(state).tool_calls.insert(id.to_string(), call_id);
                    let _ = events.unbounded_send(AgentEvent::McpToolCall {
                        request_id: id.to_string(),
                        tool: name,
                        arguments,
                        tool_use_id,
                    });
                }
            }
        }
        CliRequest::McpMessage { server, .. } => {
            process.respond_error(id, &format!("No MCP server {server}"));
        }
        CliRequest::Other { subtype, .. } => match subtype.as_str() {
            "elicitation" => process.respond(id, json!({ "action": "decline" })),
            "request_user_dialog" => process.respond(id, json!({ "behavior": "cancelled" })),
            _ => process.respond_error(id, &format!("Unsupported request: {subtype}")),
        },
    }
}

pub(in crate::model::factory) fn send_fire_and_forget(process: &Process, request: HostRequest) {
    let rx = process.request(&request);
    let _ = thread::Builder::new()
        .name("claude-req".into())
        .spawn(move || {
            if let Ok(Err(error)) = block_on(rx) {
                eprintln!("flux: claude refused {request:?}: {error}");
            }
        });
}

pub(in crate::model::factory) fn recv_with_deadline<T>(
    mut rx: futures::channel::oneshot::Receiver<T>,
    deadline: Instant,
) -> Option<Result<T, futures::channel::oneshot::Canceled>> {
    loop {
        match rx.try_recv() {
            Ok(Some(value)) => return Some(Ok(value)),
            Ok(None) => {
                if Instant::now() >= deadline {
                    return None;
                }
                thread::sleep(Duration::from_millis(25));
            }
            Err(_) => return Some(Err(futures::channel::oneshot::Canceled)),
        }
    }
}
