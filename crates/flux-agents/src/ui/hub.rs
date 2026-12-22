//! Agent calls that can open the settings window.

use std::sync::mpsc::Sender;

use flux_plugin::claude_remote::{AgentsCall, AgentsReply};
use gpui::App;

use crate::model::hub::{agents_list, open_agent_settings};

/// Carries out a plugin's `agents` call (API 0.7; no special permission) and replies.
pub fn handle_agents(call: AgentsCall, reply: Sender<AgentsReply>, cx: &mut App) {
    #[cfg(feature = "scenario")]
    if crate::hub_fake::enabled() {
        return crate::hub_fake::handle_agents(call, reply);
    }
    let answer = match call {
        AgentsCall::Default => {
            let default = agents_list(cx).into_iter().find(|agent| agent.is_default);
            AgentsReply::Default(default)
        }
        AgentsCall::List => AgentsReply::List(agents_list(cx)),
        AgentsCall::OpenSettings => {
            open_agent_settings(cx);
            AgentsReply::Done
        }
    };
    let _ = reply.send(answer);
}
