//! The exports called through the 0.6 bindings: the values converted, what 0.6 doesn't know left
//! out.

use crate::api::events::{Event, UiEvent, UiInput};
use crate::model::compat::v06::bindings::flux::plugin as v6;
use crate::model::compat::v06::{
    to_v6_limits, to_v6_query, to_v6_region, to_v6_request, to_v6_session, to_v6_steps,
    to_v6_system_event, to_v6_text, to_v6_turn,
};

/// An event for a 0.6 plugin; drops 0.7-only events (`AgentsChanged`).
pub(crate) fn event(event: &Event) -> Option<v6::events::Event> {
    use v6::events::Event as Old;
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
        Event::AgentSession(value) => Old::ClaudeSession(to_v6_session(value.clone())),
        Event::AgentSessionGone(value) => Old::ClaudeSessionGone(value.clone()),
        Event::AgentText(value) => Old::ClaudeText(to_v6_text(value.clone())),
        Event::AgentSteps((id, steps)) => {
            Old::ClaudeSteps((id.clone(), to_v6_steps(steps.clone())))
        }
        Event::AgentRequest((id, req)) => {
            Old::ClaudeRequest((id.clone(), to_v6_request(req.clone())))
        }
        Event::AgentResolved(value) => Old::ClaudeResolved(value.clone()),
        Event::AgentTurnEnded((id, turn)) => {
            Old::ClaudeTurnEnded((id.clone(), to_v6_turn(turn.clone())))
        }
        Event::AgentFailed(value) => Old::ClaudeFailed(value.clone()),
        // "Claude" of a 0.6 plugin is the default agent, as its `limits()` and `region()` answer:
        // another agent's limits or country check would read as Claude's.
        Event::AgentLimits(value) if !crate::claude_remote::reaches_v06(&value.agent) => {
            return None;
        }
        Event::AgentRegion(value) if !crate::claude_remote::reaches_v06(&value.agent) => {
            return None;
        }
        Event::AgentLimits(value) => Old::ClaudeLimits(to_v6_limits(value.clone())),
        Event::AgentRegion(value) => Old::ClaudeRegion(to_v6_region(value.state.clone())),
        Event::SystemChanged(value) => Old::SystemChanged(to_v6_system_event(*value)),
        Event::AgentAction(value) => Old::ClaudeAction(value.clone()),
        Event::TaskQuery(q) => Old::TaskQuery(v6::tasks::TaskQuery {
            id: q.id,
            query: to_v6_query(q.query.clone()),
        }),
        Event::AgentsChanged
        | Event::TriggersChanged(_)
        | Event::FlowApproval(_)
        | Event::FlowApprovalResolved(_)
        | Event::FlowNotice(_)
        | Event::FlowsChanged
        | Event::AgentImages(_) => return None,
    })
}

fn ui_input(input: &UiInput) -> v6::events::UiInput {
    use v6::events::UiEvent as Old;
    v6::events::UiInput {
        window: input.window.clone(),
        element: input.element.clone(),
        event: match &input.event {
            UiEvent::Clicked => Old::Clicked,
            UiEvent::Changed(value) => Old::Changed(value.clone()),
            UiEvent::Submitted(value) => Old::Submitted(value.clone()),
            UiEvent::Toggled(on) => Old::Toggled(*on),
            UiEvent::Selected(key) => Old::Selected(key.clone()),
            UiEvent::Activated(key) => Old::Activated(key.clone()),
            UiEvent::Expanded(expanded) => Old::Expanded(expanded.clone()),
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
    use crate::api::agent_remote::{AgentRegion, ContextUsage, RegionState, UsageLimits};
    use crate::api::bindings::flux::plugin as current;

    #[test]
    fn agents_changed_does_not_reach_a_0_6_plugin_and_agent_events_map() {
        assert!(event(&Event::AgentsChanged).is_none());
        let region = event(&Event::AgentRegion(AgentRegion {
            agent: "gemini".into(),
            agent_name: "Gemini".into(),
            state: RegionState::Blocked(("RU".into(), "Blocked".into())),
        }));
        assert!(matches!(
            region,
            Some(v6::events::Event::ClaudeRegion(
                v6::claude_remote::RegionState::Blocked((c, _))
            )) if c == "RU"
        ));
        let limits = event(&Event::AgentLimits(UsageLimits {
            agent: "claude".into(),
            agent_name: "Claude".into(),
            five_hour: Some(current::agent_remote::UsageWindow {
                percent: 25,
                resets_at: 100,
            }),
            seven_day: None,
            rejected: false,
            groups: Vec::new(),
        }));
        assert!(matches!(
            limits,
            Some(v6::events::Event::ClaudeLimits(l)) if l.five_hour.as_ref().map(|w| w.percent) == Some(25)
        ));
        let ended = event(&Event::AgentTurnEnded((
            "s1".into(),
            current::agent_remote::TurnSummary {
                turn: 1,
                files: Vec::new(),
                failed: false,
                text: "ok".into(),
                seconds: 5,
                context: Some(ContextUsage {
                    used: 1000,
                    max: 200_000,
                    percent: 1,
                }),
            },
        )));
        assert!(matches!(
            ended,
            Some(v6::events::Event::ClaudeTurnEnded((id, t))) if id == "s1" && t.seconds == 5
        ));
    }
}
