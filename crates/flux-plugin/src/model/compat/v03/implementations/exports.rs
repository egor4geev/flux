//! The exports called through the 0.3 bindings: the values converted, what 0.3 doesn't know left
//! out.

use crate::api::events::{Event, UiEvent, UiInput};
use crate::api::http::{HttpError, ResponseHead};
use crate::api::process::{OutputChannel, ProcessOutput};
use crate::api::review::ProposalOutcome;
use crate::api::server::{ServerRequest, WsMessage, WsOpen};
use crate::api::types::{CommandContext, CommandSource, EditorInfo, Position, Range};
use crate::model::compat::v03::bindings::flux::plugin as v3;

// --- The exports: the current values in, 0.3 values out ---

/// A command's context for a 0.3 plugin: the same fields.
pub(crate) fn command_context(context: &CommandContext) -> v3::types::CommandContext {
    use v3::types::CommandSource as Source;
    v3::types::CommandContext {
        source: match context.source {
            CommandSource::Palette => Source::Palette,
            CommandSource::Keys => Source::Keys,
            CommandSource::EditorMenu => Source::EditorMenu,
            CommandSource::TreeMenu => Source::TreeMenu,
            CommandSource::TabMenu => Source::TabMenu,
            CommandSource::Notification => Source::Notification,
            CommandSource::StatusBar => Source::StatusBar,
            CommandSource::Settings => Source::Settings,
        },
        editor: context.editor.as_ref().map(editor_info),
        selections: context.selections.iter().map(range).collect(),
        paths: context.paths.clone(),
        argument: context.argument.clone(),
    }
}

/// An event for a 0.3 plugin; none for one 0.3 doesn't know (0.5's: a tab closed, the file
/// dialog's answer, the service's messages, Claude's tool calls; 0.6's: Claude's sessions, the
/// computer's state, the tasks' queries).
pub(crate) fn event(event: &Event) -> Option<v3::events::Event> {
    use v3::events::Event as Old;
    Some(match event {
        Event::ActiveEditorChanged(editor) => {
            Old::ActiveEditorChanged(editor.as_ref().map(editor_info))
        }
        Event::EditorOpened(editor) => Old::EditorOpened(editor_info(editor)),
        Event::EditorClosed(id) => Old::EditorClosed(*id),
        Event::EditorChanged(id) => Old::EditorChanged(*id),
        Event::SelectionChanged(id) => Old::SelectionChanged(*id),
        Event::EditorSaved(editor) => Old::EditorSaved(editor_info(editor)),
        Event::ProjectChanged(root) => Old::ProjectChanged(root.clone()),
        Event::SettingsChanged => Old::SettingsChanged,
        Event::ToolWindowShown(window) => Old::ToolWindowShown(window.clone()),
        Event::ToolWindowHidden(window) => Old::ToolWindowHidden(window.clone()),
        Event::DialogAnswered(answer) => Old::DialogAnswered(*answer),
        Event::TextAnswered(answer) => Old::TextAnswered(answer.clone()),
        Event::Ui(input) => Old::Ui(ui_input(input)?),
        Event::Timer(id) => Old::Timer(*id),
        Event::HttpResponse(head) => Old::HttpResponse(response_head(head)),
        Event::HttpBody(chunk) => Old::HttpBody(chunk.clone()),
        Event::HttpDone((id, result)) => Old::HttpDone((*id, result.clone().map_err(http_error))),
        Event::ServerRequest(request) => Old::ServerRequest(server_request(request)),
        Event::StreamClosed(id) => Old::StreamClosed(*id),
        Event::WsOpened(open) => Old::WsOpened(ws_open(open)),
        Event::WsMessage((id, message)) => Old::WsMessage((*id, ws_message(message))),
        Event::WsClosed(id) => Old::WsClosed(*id),
        Event::ProcessOutput(output) => Old::ProcessOutput(process_output(output)),
        Event::ProcessExited(exit) => Old::ProcessExited(*exit),
        Event::TerminalExited(exit) => Old::TerminalExited(*exit),
        Event::TerminalClosed(id) => Old::TerminalClosed(*id),
        Event::ProposalAnswered((id, outcome)) => {
            Old::ProposalAnswered((*id, proposal_outcome(outcome)))
        }
        Event::GitChanged => Old::GitChanged,
        Event::DiagnosticsChanged(paths) => Old::DiagnosticsChanged(paths.clone()),
        Event::FormAnswered(answer) => Old::FormAnswered(answer.clone()),
        Event::PickerQuery(query) => Old::PickerQuery(query.clone()),
        Event::PickerChosen(chosen) => Old::PickerChosen(chosen.clone()),
        Event::LinkActivated(link) => Old::LinkActivated(link.clone()),
        Event::LinkHovered(link) => Old::LinkHovered(link.clone()),
        Event::GitDone(done) => Old::GitDone(done.clone()),
        // 0.5, 0.6 and 0.7: what a 0.3 plugin can't have asked for.
        Event::TabClosed(_)
        | Event::FilesPicked(_)
        | Event::ServiceMessage(_)
        | Event::WindowOpened(_)
        | Event::WindowClosed(_)
        | Event::ServiceStarted
        | Event::ToolCalled(_)
        | Event::ToolConfirmed(_)
        | Event::ToolCancelled(_)
        | Event::AgentsChanged
        | Event::AgentSession(_)
        | Event::AgentSessionGone(_)
        | Event::AgentText(_)
        | Event::AgentSteps(_)
        | Event::AgentRequest(_)
        | Event::AgentResolved(_)
        | Event::AgentTurnEnded(_)
        | Event::AgentFailed(_)
        | Event::AgentLimits(_)
        | Event::AgentRegion(_)
        | Event::SystemChanged(_)
        | Event::AgentAction(_)
        | Event::TaskQuery(_)
        | Event::TriggersChanged(_)
        | Event::FlowApproval(_)
        | Event::FlowApprovalResolved(_)
        | Event::FlowNotice(_)
        | Event::FlowsChanged
        | Event::AgentImages(_) => return None,
    })
}

fn editor_info(editor: &EditorInfo) -> v3::types::EditorInfo {
    v3::types::EditorInfo {
        id: editor.id,
        path: editor.path.clone(),
        language: editor.language.clone(),
        modified: editor.modified,
    }
}

fn range(range: &Range) -> v3::types::Range {
    let position = |position: &Position| v3::types::Position {
        line: position.line,
        column: position.column,
    };
    v3::types::Range {
        start: position(&range.start),
        end: position(&range.end),
    }
}

/// A window's input for a 0.3 plugin; none for a conversation's (0.5: a 0.3 plugin has none).
fn ui_input(input: &UiInput) -> Option<v3::events::UiInput> {
    use v3::events::UiEvent as Old;
    Some(v3::events::UiInput {
        window: input.window.clone(),
        element: input.element.clone(),
        event: match &input.event {
            UiEvent::Clicked => Old::Clicked,
            UiEvent::Changed(text) => Old::Changed(text.clone()),
            UiEvent::Submitted(text) => Old::Submitted(text.clone()),
            UiEvent::Toggled(on) => Old::Toggled(*on),
            UiEvent::Selected(key) => Old::Selected(key.clone()),
            UiEvent::Activated(key) => Old::Activated(key.clone()),
            UiEvent::Expanded(expanded) => Old::Expanded(expanded.clone()),
            UiEvent::RowAction(action) => Old::RowAction(action.clone()),
            UiEvent::LoadOlder
            | UiEvent::LoadNewer
            | UiEvent::Visible(_)
            | UiEvent::MessageAction(_)
            | UiEvent::MessageActionQuoted(_)
            | UiEvent::PartClicked(_)
            | UiEvent::LinkClicked(_)
            | UiEvent::QuoteClicked(_)
            | UiEvent::Composed(_)
            | UiEvent::ComposerAction(_)
            | UiEvent::DraftChanged(_)
            | UiEvent::ReplyCancelled
            | UiEvent::Edited(_)
            | UiEvent::EditCancelled
            | UiEvent::EditLast
            | UiEvent::Find
            | UiEvent::FindNext
            | UiEvent::FindPrevious
            | UiEvent::Cancelled
            | UiEvent::MediaPlayed(_)
            | UiEvent::PanelOpened(_)
            | UiEvent::PanelSearched(_)
            | UiEvent::PanelChosen(_)
            | UiEvent::PanelVisible(_)
            | UiEvent::PanelLoadMore(_)
            | UiEvent::PinnedClicked(_)
            | UiEvent::PinnedAction(_)
            | UiEvent::ComposedWith(_)
            | UiEvent::Suggest(_)
            | UiEvent::KeyboardPressed(_)
            | UiEvent::SelectionAction(_)
            | UiEvent::ForwardCancelled
            | UiEvent::PollVoted(_)
            | UiEvent::ReactionToggled(_) => return None,
        },
    })
}

fn response_head(head: &ResponseHead) -> v3::http::ResponseHead {
    v3::http::ResponseHead {
        request: head.request,
        status: head.status,
        headers: head.headers.clone(),
    }
}

fn http_error(error: HttpError) -> v3::http::HttpError {
    use v3::http::HttpError as Old;
    match error {
        HttpError::Denied(text) => Old::Denied(text),
        HttpError::Invalid(text) => Old::Invalid(text),
        HttpError::Connection(text) => Old::Connection(text),
        HttpError::TimedOut => Old::TimedOut,
        HttpError::Cancelled => Old::Cancelled,
        HttpError::TooLarge => Old::TooLarge,
    }
}

fn server_request(request: &ServerRequest) -> v3::server::ServerRequest {
    v3::server::ServerRequest {
        id: request.id,
        method: request.method.clone(),
        path: request.path.clone(),
        headers: request.headers.clone(),
        body: request.body.clone(),
    }
}

fn ws_open(open: &WsOpen) -> v3::server::WsOpen {
    v3::server::WsOpen {
        connection: open.connection,
        path: open.path.clone(),
        headers: open.headers.clone(),
    }
}

fn ws_message(message: &WsMessage) -> v3::server::WsMessage {
    match message {
        WsMessage::Text(text) => v3::server::WsMessage::Text(text.clone()),
        WsMessage::Binary(bytes) => v3::server::WsMessage::Binary(bytes.clone()),
    }
}

fn process_output(output: &ProcessOutput) -> v3::process::ProcessOutput {
    v3::process::ProcessOutput {
        process: output.process,
        channel: match output.channel {
            OutputChannel::Stdout => v3::process::OutputChannel::Stdout,
            OutputChannel::Stderr => v3::process::OutputChannel::Stderr,
        },
        bytes: output.bytes.clone(),
    }
}

fn proposal_outcome(outcome: &ProposalOutcome) -> v3::review::ProposalOutcome {
    use v3::review::ProposalOutcome as Old;
    match outcome {
        ProposalOutcome::Accepted(text) => Old::Accepted(text.clone()),
        ProposalOutcome::Rejected => Old::Rejected,
        ProposalOutcome::Closed => Old::Closed,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn events_of_0_5_dont_reach_a_0_3_plugin() {
        assert!(event(&Event::ServiceStarted).is_none());
        assert!(event(&Event::ServiceMessage((Some(1), "x".into()))).is_none());
        assert!(event(&Event::ToolCancelled(1)).is_none());
        assert!(matches!(
            event(&Event::PickerChosen((2, None))),
            Some(v3::events::Event::PickerChosen((2, None)))
        ));
        let input = Event::Ui(UiInput {
            window: "board".into(),
            element: "chat".into(),
            event: UiEvent::LoadOlder,
        });
        assert!(event(&input).is_none());
        let input = Event::Ui(UiInput {
            window: "board".into(),
            element: "rows".into(),
            event: UiEvent::RowAction(("TRACK-1".into(), "take".into())),
        });
        assert!(matches!(event(&input), Some(v3::events::Event::Ui(_))));
    }
}
