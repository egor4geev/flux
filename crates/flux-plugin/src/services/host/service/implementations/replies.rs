//! What the service gets for a call that needs a window: it has none.

use crate::runtime::{EditorCall, EditorReply, WindowCall, WindowReply};

/// Why a window-only call fails in the service.
pub(crate) const NO_WINDOW: &str = "The plugin's service has no window";

/// The service's answer to a call about documents: there are none.
pub(in crate::services::host::service) fn editor_reply(call: &EditorCall) -> EditorReply {
    match call {
        EditorCall::Active => EditorReply::Editor(None),
        EditorCall::List => EditorReply::Editors(Vec::new()),
        EditorCall::Text(_) => EditorReply::Text(None),
        EditorCall::Selections(_) => EditorReply::Selections(Vec::new()),
        EditorCall::SetSelections(..) | EditorCall::Edit(..) | EditorCall::Save(_) => {
            EditorReply::Done(Err(NO_WINDOW.into()))
        }
        EditorCall::Open(..) => EditorReply::Opened(Err(NO_WINDOW.into())),
    }
}

/// The service's answer to a call of the window's interfaces; none for one without an answer.
pub(in crate::services::host::service) fn window_reply(call: &WindowCall) -> Option<WindowReply> {
    fn failed<T>() -> Result<T, String> {
        Err(NO_WINDOW.to_string())
    }
    Some(match call {
        WindowCall::CloseEditor(_)
        | WindowCall::SendText { .. }
        | WindowCall::ShowTerminal { .. }
        | WindowCall::Propose { .. }
        | WindowCall::SetLinkPatterns(_)
        | WindowCall::SwitchContext { .. }
        | WindowCall::AddToDraft { .. } => WindowReply::Done(failed()),
        WindowCall::NewClaudeSession(_) => WindowReply::Session(failed()),
        WindowCall::OpenChats => WindowReply::Chats(Vec::new()),
        WindowCall::OpenTerminal(_) => WindowReply::Opened(failed()),
        WindowCall::Repositories => WindowReply::Repositories(Vec::new()),
        WindowCall::GitStatus => WindowReply::Changes(Vec::new()),
        WindowCall::GitDiff(_) => WindowReply::Text(failed()),
        WindowCall::Diagnostics(_) => WindowReply::Diagnostics(Vec::new()),
        WindowCall::GitBranches(_) => WindowReply::Branches(failed()),
        WindowCall::CloseTerminal(_)
        | WindowCall::Withdraw(_)
        | WindowCall::PublishDiagnostics { .. }
        | WindowCall::ClearDiagnostics
        | WindowCall::OpenUrl(_)
        | WindowCall::CopyText(_)
        | WindowCall::OpenFile { .. }
        | WindowCall::OpenSettings
        | WindowCall::GitNewBranch { .. }
        | WindowCall::GitCheckout { .. }
        | WindowCall::SetCommitTemplate(_)
        | WindowCall::DescribeLink { .. }
        | WindowCall::RemoveContext(_) => return None,
    })
}

/// The interface of a window's call, for the log.
pub(in crate::services::host::service) fn window_call_name(call: &WindowCall) -> &'static str {
    match call {
        WindowCall::CloseEditor(_) => "editors.close",
        WindowCall::OpenTerminal(_)
        | WindowCall::SendText { .. }
        | WindowCall::ShowTerminal { .. }
        | WindowCall::CloseTerminal(_) => "terminal",
        WindowCall::Propose { .. } | WindowCall::Withdraw(_) => "review",
        WindowCall::Repositories
        | WindowCall::GitStatus
        | WindowCall::GitDiff(_)
        | WindowCall::GitBranches(_)
        | WindowCall::GitNewBranch { .. }
        | WindowCall::GitCheckout { .. }
        | WindowCall::SetCommitTemplate(_) => "git",
        WindowCall::Diagnostics(_)
        | WindowCall::PublishDiagnostics { .. }
        | WindowCall::ClearDiagnostics => "diagnostics",
        WindowCall::OpenUrl(_)
        | WindowCall::CopyText(_)
        | WindowCall::OpenFile { .. }
        | WindowCall::OpenSettings => "system",
        WindowCall::SetLinkPatterns(_) | WindowCall::DescribeLink { .. } => "links",
        WindowCall::NewClaudeSession(_) | WindowCall::OpenChats | WindowCall::AddToDraft { .. } => {
            "agent"
        }
        WindowCall::SwitchContext { .. } | WindowCall::RemoveContext(_) => "contexts",
    }
}
