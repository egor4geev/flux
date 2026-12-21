use std::sync::mpsc;
use std::time::{Duration, Instant};

use crate::claude_remote::{AgentsCall, AgentsReply, RemoteCall, RemoteReply};
use crate::host::{HostState, no_answer};
use crate::runtime::HostCall;
use crate::services::host::window::missing;

/// How long the plugin waits for the app's reply.
const REMOTE_TIMEOUT: Duration = Duration::from_secs(10);

/// …to `limits` / `all-limits`: probing an agent CLI (`/usage`) can take several seconds.
const LIMITS_TIMEOUT: Duration = Duration::from_secs(20);

/// …to `new-session`: the project's window may have to open first, or an ACP handshake run.
const NEW_SESSION_TIMEOUT: Duration = Duration::from_secs(30);

impl HostState {
    pub(in crate::services::host::claude_remote) fn require_remote(&self) -> Result<(), String> {
        if !self.entry.manifest.permissions.claude_remote {
            return Err(missing("work with agent sessions", "agent-remote = true"));
        }
        Ok(())
    }

    /// Asks the app and waits for its reply; a failure is the app's reason.
    pub(in crate::services::host::claude_remote) fn remote(
        &mut self,
        call: RemoteCall,
    ) -> Result<RemoteReply, String> {
        self.require_remote()?;
        let timeout = match call {
            RemoteCall::NewSession(_) => NEW_SESSION_TIMEOUT,
            RemoteCall::Limits { .. } | RemoteCall::AllLimits => LIMITS_TIMEOUT,
            _ => REMOTE_TIMEOUT,
        };
        let (reply, answer) = mpsc::channel();
        self.call(HostCall::Claude { call, reply });
        let started = Instant::now();
        let answer = answer.recv_timeout(timeout);
        self.waited += started.elapsed();
        match answer {
            Ok(RemoteReply::Failed(error)) => Err(error),
            Ok(reply) => Ok(reply),
            Err(_) => Err(no_answer()),
        }
    }

    pub(in crate::services::host::claude_remote) fn remote_done(
        &mut self,
        call: RemoteCall,
    ) -> Result<(), String> {
        match self.remote(call)? {
            RemoteReply::Done => Ok(()),
            _ => Err(no_answer()),
        }
    }

    pub(in crate::services::host::claude_remote) fn agents_call(
        &mut self,
        call: AgentsCall,
    ) -> Option<AgentsReply> {
        let (reply, answer) = mpsc::channel();
        self.call(HostCall::Agents { call, reply });
        let started = Instant::now();
        let answer = answer.recv_timeout(REMOTE_TIMEOUT).ok();
        self.waited += started.elapsed();
        answer
    }
}
