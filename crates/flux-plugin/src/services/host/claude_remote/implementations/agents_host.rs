//! The `agents` interface: the agents a plugin may talk to.

use std::sync::mpsc;

use crate::api::agents as wit_agents;
use crate::claude_remote::{AgentsCall, AgentsReply};
use crate::runtime::{HostCall, State};
use crate::services::host::claude_remote::agent_info;

impl wit_agents::Host for State {
    fn default_agent(&mut self) -> Option<wit_agents::AgentInfo> {
        match self.host.agents_call(AgentsCall::Default) {
            Some(AgentsReply::Default(info)) => info.map(agent_info),
            _ => None,
        }
    }

    fn list_agents(&mut self) -> Vec<wit_agents::AgentInfo> {
        match self.host.agents_call(AgentsCall::List) {
            Some(AgentsReply::List(list)) => list.into_iter().map(agent_info).collect(),
            _ => Vec::new(),
        }
    }

    fn open_settings(&mut self) {
        let (reply, _) = mpsc::channel();
        self.host.call(HostCall::Agents {
            call: AgentsCall::OpenSettings,
            reply,
        });
    }
}
