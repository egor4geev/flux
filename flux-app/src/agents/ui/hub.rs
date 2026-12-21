//! Agent calls that can open the settings window.

use std::sync::mpsc::Sender;

use flux_plugin::claude_remote::{AgentsCall, AgentsReply};
use gpui::App;

use crate::agents::model::hub::agents_list;
use crate::workspace::Workspace;

/// Carries out a plugin's `agents` call (API 0.7; no special permission) and replies.
pub(crate) fn handle_agents(call: AgentsCall, reply: Sender<AgentsReply>, cx: &mut App) {
    #[cfg(feature = "scenario")]
    if crate::agents::hub_fake::enabled() {
        return crate::agents::hub_fake::handle_agents(call, reply);
    }
    let answer = match call {
        AgentsCall::Default => {
            let default = agents_list(cx).into_iter().find(|agent| agent.is_default);
            AgentsReply::Default(default)
        }
        AgentsCall::List => AgentsReply::List(agents_list(cx)),
        AgentsCall::OpenSettings => {
            let target = cx
                .active_window()
                .into_iter()
                .chain(cx.windows())
                .find_map(|window| window.downcast::<Workspace>());
            if let Some(window) = target {
                let _ = window.update(cx, |_, window, cx| {
                    window.dispatch_action(
                        Box::new(crate::base::actions::OpenSettingsSection(
                            crate::base::api::SettingsSection::Agents,
                        )),
                        cx,
                    );
                });
            }
            AgentsReply::Done
        }
    };
    let _ = reply.send(answer);
}
