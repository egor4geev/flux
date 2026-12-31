use flux_dap::{DebugCommand, DebugEvent, EvaluateContext};

use crate::debug::model::debugger::Awaited;

impl Awaited {
    /// What the answer to a command will be; nothing — it has none, or nobody waits for it.
    pub(in crate::debug::model::debugger) fn by(command: &DebugCommand) -> Option<Self> {
        match command {
            DebugCommand::Scopes(frame) => Some(Self::Scopes(*frame)),
            DebugCommand::Variables { of, .. } => Some(Self::Variables(*of)),
            DebugCommand::Evaluate {
                request,
                context: EvaluateContext::Watch,
                ..
            } => Some(Self::Watch(*request)),
            _ => None,
        }
    }

    /// What has been answered with an event.
    pub(in crate::debug::model::debugger) fn answered(event: &DebugEvent) -> Option<Self> {
        match event {
            DebugEvent::Scopes { frame, .. } => Some(Self::Scopes(*frame)),
            DebugEvent::Variables { of, .. } => Some(Self::Variables(*of)),
            DebugEvent::Evaluated { request, .. } => Some(Self::Watch(*request)),
            _ => None,
        }
    }
}
