//! The `claude-remote` interface (API 0.6): Claude's sessions for remote work.

use crate::api::agent_remote as wit;
use crate::claude_remote::{AwakeMode, NewSession, RemoteCall, RemoteReply, SystemState};
use crate::host::no_answer;
use crate::runtime::State;
use crate::services::host::claude_remote::{
    agent_region, answer, from_mode, limits, project, region, rollback_check, session,
    transcript_item,
};

impl wit::Host for State {
    fn watch(&mut self, on: bool) -> Result<(), String> {
        let host = &mut self.host;
        host.require_remote()?;
        if on {
            // Among the watchers before the app hears of it: what it posts at once arrives.
            if host.watching.is_none() {
                host.watching = Some(crate::claude_remote::watch(&host.id, &host.events));
            }
        } else {
            host.watching = None;
        }
        let result = host.remote_done(RemoteCall::Watch(on));
        if result.is_err() && on {
            host.watching = None;
        }
        result
    }

    fn sessions(&mut self) -> Result<Vec<wit::Session>, String> {
        match self.host.remote(RemoteCall::Sessions)? {
            RemoteReply::Sessions(sessions) => Ok(sessions.into_iter().map(session).collect()),
            _ => Err(no_answer()),
        }
    }

    fn transcript(
        &mut self,
        session: String,
        count: u32,
    ) -> Result<Vec<wit::TranscriptItem>, String> {
        match self
            .host
            .remote(RemoteCall::Transcript { session, count })?
        {
            RemoteReply::Transcript(items) => Ok(items.into_iter().map(transcript_item).collect()),
            _ => Err(no_answer()),
        }
    }

    fn send(&mut self, session: String, text: String, images: Vec<String>) -> Result<(), String> {
        self.host.remote_done(RemoteCall::Send {
            session,
            text,
            images,
        })
    }

    fn answer(
        &mut self,
        session: String,
        request: String,
        response: wit::Response,
    ) -> Result<(), String> {
        self.host.remote_done(RemoteCall::Answer {
            session,
            request,
            answer: answer(response),
        })
    }

    fn interrupt(&mut self, session: String) -> Result<(), String> {
        self.host.remote_done(RemoteCall::Interrupt { session })
    }

    fn set_mode(&mut self, session: String, mode: wit::Mode) -> Result<(), String> {
        if mode == wit::Mode::Other {
            return Err("claude-remote.set-mode: `other` can't be set".into());
        }
        self.host.remote_done(RemoteCall::SetMode {
            session,
            mode: from_mode(mode),
        })
    }

    fn rename(&mut self, session: String, title: String) -> Result<(), String> {
        if title.trim().is_empty() {
            return Err("claude-remote.rename: the title is empty".into());
        }
        self.host.remote_done(RemoteCall::Rename { session, title })
    }

    fn close(&mut self, session: String) -> Result<(), String> {
        self.host.remote_done(RemoteCall::Close { session })
    }

    fn new_session(&mut self, spec: wit::NewSessionSpec) -> Result<String, String> {
        if spec.mode == wit::Mode::Other {
            return Err("agent-remote.new-session: the mode `other` can't be set".into());
        }
        let call = RemoteCall::NewSession(NewSession {
            agent: spec.agent,
            project: spec.project,
            title: spec.title,
            prompt: spec.prompt,
            attachments: spec.attachments,
            images: spec.images,
            mode: from_mode(spec.mode),
        });
        match self.host.remote(call)? {
            RemoteReply::Session(id) => Ok(id),
            _ => Err(no_answer()),
        }
    }

    fn turn_diff(&mut self, session: String, turn: Option<u32>) -> Result<String, String> {
        match self.host.remote(RemoteCall::TurnDiff { session, turn })? {
            RemoteReply::Text(diff) => Ok(diff),
            _ => Err(no_answer()),
        }
    }

    fn check_rollback(
        &mut self,
        session: String,
        turn: Option<u32>,
    ) -> Result<wit::RollbackCheck, String> {
        match self
            .host
            .remote(RemoteCall::CheckRollback { session, turn })?
        {
            RemoteReply::Rollback(check) => Ok(rollback_check(check)),
            _ => Err(no_answer()),
        }
    }

    fn rollback(&mut self, session: String, turn: Option<u32>) -> Result<(), String> {
        self.host
            .remote_done(RemoteCall::Rollback { session, turn })
    }

    fn limits(&mut self, agent: Option<String>) -> Result<wit::UsageLimits, String> {
        match self.host.remote(RemoteCall::Limits { agent })? {
            RemoteReply::Limits(value) => Ok(limits(value)),
            _ => Err(no_answer()),
        }
    }

    fn all_limits(&mut self) -> Result<Vec<wit::UsageLimits>, String> {
        match self.host.remote(RemoteCall::AllLimits)? {
            RemoteReply::AllLimits(list) => Ok(list.into_iter().map(limits).collect()),
            _ => Err(no_answer()),
        }
    }

    fn region(
        &mut self,
        agent: Option<String>,
        check_again: bool,
    ) -> Result<wit::RegionState, String> {
        match self.host.remote(RemoteCall::Region {
            agent,
            again: check_again,
        })? {
            RemoteReply::Region(state) => Ok(region(state)),
            _ => Err(no_answer()),
        }
    }

    fn all_regions(&mut self, check_again: bool) -> Result<Vec<wit::AgentRegion>, String> {
        match self
            .host
            .remote(RemoteCall::AllRegions { again: check_again })?
        {
            RemoteReply::AllRegions(list) => Ok(list.into_iter().map(agent_region).collect()),
            _ => Err(no_answer()),
        }
    }

    fn projects(&mut self) -> Result<Vec<wit::Project>, String> {
        match self.host.remote(RemoteCall::Projects)? {
            RemoteReply::Projects(projects) => Ok(projects.into_iter().map(project).collect()),
            _ => Err(no_answer()),
        }
    }

    fn set_awake(&mut self, mode: wit::Awake) -> Result<(), String> {
        let mode = match mode {
            wit::Awake::Off => AwakeMode::Off,
            wit::Awake::Always => AwakeMode::Always,
            wit::Awake::OnPower => AwakeMode::OnPower,
        };
        self.host.remote_done(RemoteCall::SetAwake(mode))
    }

    fn system_status(&mut self) -> Result<wit::SystemState, String> {
        match self.host.remote(RemoteCall::System)? {
            RemoteReply::System(SystemState {
                screen_locked,
                on_power,
            }) => Ok(wit::SystemState {
                screen_locked,
                on_power,
            }),
            _ => Err(no_answer()),
        }
    }
}
