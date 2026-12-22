//! The exports called through the 0.2 bindings: the values converted, what 0.2 doesn't know left
//! out.

use crate::api::events::{Event, UiEvent, UiInput};
use crate::api::http::{HttpError, ResponseHead};
use crate::api::process::{OutputChannel, ProcessOutput};
use crate::api::review::ProposalOutcome;
use crate::api::server::{ServerRequest, WsMessage, WsOpen};
use crate::api::types::{CommandContext, CommandSource, EditorInfo, Position, Range};
use crate::model::compat::v02::bindings::flux::plugin as v2;

// --- The exports: the current values in, 0.2 values out ---

/// A command's context for a 0.2 plugin: without the argument; a source 0.2 doesn't know (a
/// settings button — a 0.2 manifest has none) as the palette.
pub(crate) fn command_context(context: &CommandContext) -> v2::types::CommandContext {
    use v2::types::CommandSource as Source;
    v2::types::CommandContext {
        source: match context.source {
            CommandSource::Palette | CommandSource::Settings => Source::Palette,
            CommandSource::Keys => Source::Keys,
            CommandSource::EditorMenu => Source::EditorMenu,
            CommandSource::TreeMenu => Source::TreeMenu,
            CommandSource::TabMenu => Source::TabMenu,
            CommandSource::Notification => Source::Notification,
            CommandSource::StatusBar => Source::StatusBar,
        },
        editor: context.editor.as_ref().map(editor_info),
        selections: context.selections.iter().map(range).collect(),
        paths: context.paths.clone(),
    }
}

/// An event for a 0.2 plugin; none for one 0.2 doesn't know (the answer to a form, a picker's
/// query…) — such a plugin never asked for it.
pub(crate) fn event(event: &Event) -> Option<v2::events::Event> {
    use v2::events::Event as Old;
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
        // 0.3, 0.5, 0.6 and 0.7: what a 0.2 plugin can't have asked for.
        Event::FormAnswered(_)
        | Event::PickerQuery(_)
        | Event::PickerChosen(_)
        | Event::LinkActivated(_)
        | Event::LinkHovered(_)
        | Event::GitDone(_)
        | Event::TabClosed(_)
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

fn editor_info(editor: &EditorInfo) -> v2::types::EditorInfo {
    v2::types::EditorInfo {
        id: editor.id,
        path: editor.path.clone(),
        language: editor.language.clone(),
        modified: editor.modified,
    }
}

fn range(range: &Range) -> v2::types::Range {
    let position = |position: &Position| v2::types::Position {
        line: position.line,
        column: position.column,
    };
    v2::types::Range {
        start: position(&range.start),
        end: position(&range.end),
    }
}

/// A window's input for a 0.2 plugin; none for a row's button (0.3: a 0.2 plugin has none).
fn ui_input(input: &UiInput) -> Option<v2::events::UiInput> {
    use v2::events::UiEvent as Old;
    Some(v2::events::UiInput {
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
            // 0.3 and 0.5: a row's button, a conversation — a 0.2 plugin has none.
            UiEvent::RowAction(_)
            | UiEvent::LoadOlder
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

fn response_head(head: &ResponseHead) -> v2::http::ResponseHead {
    v2::http::ResponseHead {
        request: head.request,
        status: head.status,
        headers: head.headers.clone(),
    }
}

fn http_error(error: HttpError) -> v2::http::HttpError {
    use v2::http::HttpError as Old;
    match error {
        HttpError::Denied(text) => Old::Denied(text),
        HttpError::Invalid(text) => Old::Invalid(text),
        HttpError::Connection(text) => Old::Connection(text),
        HttpError::TimedOut => Old::TimedOut,
        HttpError::Cancelled => Old::Cancelled,
        HttpError::TooLarge => Old::TooLarge,
    }
}

fn server_request(request: &ServerRequest) -> v2::server::ServerRequest {
    v2::server::ServerRequest {
        id: request.id,
        method: request.method.clone(),
        path: request.path.clone(),
        headers: request.headers.clone(),
        body: request.body.clone(),
    }
}

fn ws_open(open: &WsOpen) -> v2::server::WsOpen {
    v2::server::WsOpen {
        connection: open.connection,
        path: open.path.clone(),
        headers: open.headers.clone(),
    }
}

fn ws_message(message: &WsMessage) -> v2::server::WsMessage {
    match message {
        WsMessage::Text(text) => v2::server::WsMessage::Text(text.clone()),
        WsMessage::Binary(bytes) => v2::server::WsMessage::Binary(bytes.clone()),
    }
}

fn process_output(output: &ProcessOutput) -> v2::process::ProcessOutput {
    v2::process::ProcessOutput {
        process: output.process,
        channel: match output.channel {
            OutputChannel::Stdout => v2::process::OutputChannel::Stdout,
            OutputChannel::Stderr => v2::process::OutputChannel::Stderr,
        },
        bytes: output.bytes.clone(),
    }
}

fn proposal_outcome(outcome: &ProposalOutcome) -> v2::review::ProposalOutcome {
    use v2::review::ProposalOutcome as Old;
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
    fn a_settings_button_is_the_palette_for_an_old_plugin() {
        let context = CommandContext {
            source: CommandSource::Settings,
            editor: None,
            selections: vec![Range {
                start: Position { line: 1, column: 2 },
                end: Position { line: 3, column: 4 },
            }],
            paths: vec!["/p/a.rs".into()],
            argument: Some("TRACK-1".into()),
        };
        let old = command_context(&context);
        assert!(matches!(old.source, v2::types::CommandSource::Palette));
        assert_eq!(old.selections[0].end.column, 4);
        assert_eq!(old.paths, vec!["/p/a.rs".to_string()]);
    }

    #[test]
    fn new_events_dont_reach_an_old_plugin() {
        assert!(event(&Event::PickerChosen((1, None))).is_none());
        assert!(event(&Event::GitDone((1, Ok(())))).is_none());
        assert!(matches!(
            event(&Event::Timer(3)),
            Some(v2::events::Event::Timer(3))
        ));
    }
}
