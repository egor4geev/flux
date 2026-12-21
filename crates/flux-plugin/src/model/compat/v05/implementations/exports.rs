//! The exports called through the 0.5 bindings: the values converted, what 0.5 doesn't know left
//! out.

use crate::api::events::{Event, UiEvent, UiInput};
use crate::model::compat::v05::bindings::flux::plugin as v5;

/// An event for a 0.5 plugin; none for one 0.5 doesn't know (0.6's: Claude's sessions, the
/// computer's state, a pult's action, a query for tasks).
pub(crate) fn event(event: &Event) -> Option<v5::events::Event> {
    use v5::events::Event as Old;
    Some(match event {
        Event::ActiveEditorChanged(value) => Old::ActiveEditorChanged(value.clone()),
        Event::EditorOpened(value) => Old::EditorOpened(value.clone()),
        Event::EditorClosed(value) => Old::EditorClosed(*value),
        Event::EditorChanged(value) => Old::EditorChanged(*value),
        Event::SelectionChanged(value) => Old::SelectionChanged(*value),
        Event::EditorSaved(value) => Old::EditorSaved(value.clone()),
        Event::ProjectChanged(value) => Old::ProjectChanged(value.clone()),
        Event::SettingsChanged => Old::SettingsChanged,
        Event::ToolWindowShown(value) => Old::ToolWindowShown(value.clone()),
        Event::ToolWindowHidden(value) => Old::ToolWindowHidden(value.clone()),
        Event::DialogAnswered(value) => Old::DialogAnswered(*value),
        Event::TextAnswered(value) => Old::TextAnswered(value.clone()),
        Event::Ui(input) => Old::Ui(ui_input(input)),
        Event::Timer(value) => Old::Timer(*value),
        Event::HttpResponse(value) => Old::HttpResponse(value.clone()),
        Event::HttpBody(value) => Old::HttpBody(value.clone()),
        Event::HttpDone(value) => Old::HttpDone(value.clone()),
        Event::ServerRequest(value) => Old::ServerRequest(value.clone()),
        Event::StreamClosed(value) => Old::StreamClosed(*value),
        Event::WsOpened(value) => Old::WsOpened(value.clone()),
        Event::WsMessage(value) => Old::WsMessage(value.clone()),
        Event::WsClosed(value) => Old::WsClosed(*value),
        Event::ProcessOutput(value) => Old::ProcessOutput(value.clone()),
        Event::ProcessExited(value) => Old::ProcessExited(*value),
        Event::TerminalExited(value) => Old::TerminalExited(*value),
        Event::TerminalClosed(value) => Old::TerminalClosed(*value),
        Event::ProposalAnswered(value) => Old::ProposalAnswered(value.clone()),
        Event::GitChanged => Old::GitChanged,
        Event::DiagnosticsChanged(value) => Old::DiagnosticsChanged(value.clone()),
        Event::FormAnswered(value) => Old::FormAnswered(value.clone()),
        Event::PickerQuery(value) => Old::PickerQuery(value.clone()),
        Event::PickerChosen(value) => Old::PickerChosen(value.clone()),
        Event::LinkActivated(value) => Old::LinkActivated(value.clone()),
        Event::LinkHovered(value) => Old::LinkHovered(value.clone()),
        Event::GitDone(value) => Old::GitDone(value.clone()),
        Event::TabClosed(value) => Old::TabClosed(value.clone()),
        Event::FilesPicked(value) => Old::FilesPicked(value.clone()),
        Event::ServiceMessage(value) => Old::ServiceMessage(value.clone()),
        Event::WindowOpened(value) => Old::WindowOpened(*value),
        Event::WindowClosed(value) => Old::WindowClosed(*value),
        Event::ServiceStarted => Old::ServiceStarted,
        Event::ToolCalled(value) => Old::ToolCalled(value.clone()),
        Event::ToolConfirmed(value) => Old::ToolConfirmed(*value),
        Event::ToolCancelled(value) => Old::ToolCancelled(*value),
        // 0.6 and 0.7: what a 0.5 plugin can't have asked for.
        Event::AgentsChanged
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

/// A window's input for a 0.5 plugin: the same events (0.6 added none).
fn ui_input(input: &UiInput) -> v5::events::UiInput {
    use v5::events::UiEvent as Old;
    v5::events::UiInput {
        window: input.window.clone(),
        element: input.element.clone(),
        event: match &input.event {
            UiEvent::Clicked => Old::Clicked,
            UiEvent::Changed(value) => Old::Changed(value.clone()),
            UiEvent::Submitted(value) => Old::Submitted(value.clone()),
            UiEvent::Toggled(value) => Old::Toggled(*value),
            UiEvent::Selected(value) => Old::Selected(value.clone()),
            UiEvent::Activated(value) => Old::Activated(value.clone()),
            UiEvent::Expanded(value) => Old::Expanded(value.clone()),
            UiEvent::RowAction(value) => Old::RowAction(value.clone()),
            UiEvent::LoadOlder => Old::LoadOlder,
            UiEvent::LoadNewer => Old::LoadNewer,
            UiEvent::Visible(value) => Old::Visible(value.clone()),
            UiEvent::MessageAction(value) => Old::MessageAction(value.clone()),
            UiEvent::MessageActionQuoted(value) => Old::MessageActionQuoted(value.clone()),
            UiEvent::PartClicked(value) => Old::PartClicked(value.clone()),
            UiEvent::LinkClicked(value) => Old::LinkClicked(value.clone()),
            UiEvent::QuoteClicked(value) => Old::QuoteClicked(value.clone()),
            UiEvent::Composed(value) => Old::Composed(value.clone()),
            UiEvent::ComposedWith(value) => Old::ComposedWith(value.clone()),
            UiEvent::ComposerAction(value) => Old::ComposerAction(value.clone()),
            UiEvent::DraftChanged(value) => Old::DraftChanged(value.clone()),
            UiEvent::ReplyCancelled => Old::ReplyCancelled,
            UiEvent::Edited(value) => Old::Edited(value.clone()),
            UiEvent::EditCancelled => Old::EditCancelled,
            UiEvent::EditLast => Old::EditLast,
            UiEvent::Find => Old::Find,
            UiEvent::FindNext => Old::FindNext,
            UiEvent::FindPrevious => Old::FindPrevious,
            UiEvent::Cancelled => Old::Cancelled,
            UiEvent::MediaPlayed(value) => Old::MediaPlayed(value.clone()),
            UiEvent::PanelOpened(value) => Old::PanelOpened(*value),
            UiEvent::PanelSearched(value) => Old::PanelSearched(value.clone()),
            UiEvent::PanelChosen(value) => Old::PanelChosen(value.clone()),
            UiEvent::PanelVisible(value) => Old::PanelVisible(value.clone()),
            UiEvent::PanelLoadMore(value) => Old::PanelLoadMore(*value),
            UiEvent::PinnedClicked(value) => Old::PinnedClicked(value.clone()),
            UiEvent::PinnedAction(value) => Old::PinnedAction(value.clone()),
            UiEvent::Suggest(value) => Old::Suggest(value.clone()),
            UiEvent::KeyboardPressed(value) => Old::KeyboardPressed(value.clone()),
            UiEvent::SelectionAction(value) => Old::SelectionAction(value.clone()),
            UiEvent::ForwardCancelled => Old::ForwardCancelled,
            UiEvent::PollVoted(value) => Old::PollVoted(value.clone()),
            UiEvent::ReactionToggled(value) => Old::ReactionToggled(value.clone()),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::agent_remote::{SystemEvent, UsageLimits};
    use crate::api::tasks::{Query, TaskQuery};

    #[test]
    fn events_of_0_6_dont_reach_a_0_5_plugin() {
        assert!(event(&Event::SystemChanged(SystemEvent::WillSleep)).is_none());
        assert!(event(&Event::AgentSessionGone("s".into())).is_none());
        assert!(event(&Event::AgentsChanged).is_none());
        assert!(
            event(&Event::AgentLimits(UsageLimits {
                agent: "claude".into(),
                agent_name: "Claude".into(),
                five_hour: None,
                seven_day: None,
                rejected: false,
                groups: Vec::new(),
            }))
            .is_none()
        );
        assert!(
            event(&Event::TaskQuery(TaskQuery {
                id: 1,
                query: Query::Mine,
            }))
            .is_none()
        );
        assert!(matches!(
            event(&Event::ServiceMessage((Some(2), "hi".into()))),
            Some(v5::events::Event::ServiceMessage((Some(2), _)))
        ));
        let input = Event::Ui(UiInput {
            window: "chats".into(),
            element: "chat".into(),
            event: UiEvent::PollVoted(("m".into(), 1, vec![0])),
        });
        assert!(matches!(
            event(&input),
            Some(v5::events::Event::Ui(v5::events::UiInput {
                event: v5::events::UiEvent::PollVoted(_),
                ..
            }))
        ));
    }
}
