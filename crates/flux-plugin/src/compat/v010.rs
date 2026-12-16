//! 0.8 through 0.10 share one event shape. Use 0.10's bindings for all three and
//! omit agent-images, added in 0.11. All host imports still use the current types.

use wasmtime::component::{HasSelf, Linker};

use crate::api::bindings::flux::plugin as current;
use crate::api::events::{Event, UiEvent, UiInput};
use crate::runtime::State;

pub(crate) mod bindings {
    wasmtime::component::bindgen!({
        path: "wit/v0.10",
        world: "plugin",
        with: {
            "flux:plugin/types@0.10.0": crate::api::bindings::flux::plugin::types,
            "flux:plugin/log@0.10.0": crate::api::bindings::flux::plugin::log,
            "flux:plugin/i18n@0.10.0": crate::api::i18n,
            "flux:plugin/commands@0.10.0": crate::api::bindings::flux::plugin::commands,
            "flux:plugin/notifications@0.10.0": crate::api::bindings::flux::plugin::notifications,
            "flux:plugin/dialogs@0.10.0": crate::api::bindings::flux::plugin::dialogs,
            "flux:plugin/editors@0.10.0": crate::api::bindings::flux::plugin::editors,
            "flux:plugin/project@0.10.0": crate::api::bindings::flux::plugin::project,
            "flux:plugin/storage@0.10.0": crate::api::bindings::flux::plugin::storage,
            "flux:plugin/settings@0.10.0": crate::api::bindings::flux::plugin::settings,
            "flux:plugin/status-bar@0.10.0": crate::api::bindings::flux::plugin::status_bar,
            "flux:plugin/ui@0.10.0": crate::api::bindings::flux::plugin::ui,
            "flux:plugin/http@0.10.0": crate::api::bindings::flux::plugin::http,
            "flux:plugin/server@0.10.0": crate::api::bindings::flux::plugin::server,
            "flux:plugin/process@0.10.0": crate::api::bindings::flux::plugin::process,
            "flux:plugin/terminal@0.10.0": crate::api::bindings::flux::plugin::terminal,
            "flux:plugin/review@0.10.0": crate::api::bindings::flux::plugin::review,
            "flux:plugin/git@0.10.0": crate::api::bindings::flux::plugin::git,
            "flux:plugin/diagnostics@0.10.0": crate::api::bindings::flux::plugin::diagnostics,
            "flux:plugin/secrets@0.10.0": crate::api::bindings::flux::plugin::secrets,
            "flux:plugin/timers@0.10.0": crate::api::bindings::flux::plugin::timers,
            "flux:plugin/system@0.10.0": crate::api::bindings::flux::plugin::system,
            "flux:plugin/picker@0.10.0": crate::api::bindings::flux::plugin::picker,
            "flux:plugin/links@0.10.0": crate::api::bindings::flux::plugin::links,
            "flux:plugin/agents@0.10.0": crate::api::bindings::flux::plugin::agents,
            "flux:plugin/agent@0.10.0": crate::api::bindings::flux::plugin::agent,
            "flux:plugin/contexts@0.10.0": crate::api::bindings::flux::plugin::contexts,
            "flux:plugin/service@0.10.0": crate::api::bindings::flux::plugin::service,
            "flux:plugin/tools@0.10.0": crate::api::bindings::flux::plugin::tools,
            "flux:plugin/agent-remote@0.10.0": crate::api::bindings::flux::plugin::agent_remote,
            "flux:plugin/tasks@0.10.0": crate::api::bindings::flux::plugin::tasks,
            "flux:plugin/automation@0.10.0": crate::api::bindings::flux::plugin::automation,
            "flux:plugin/media@0.10.0": crate::api::bindings::flux::plugin::media,
        },
    });
}

/// The version this module answers.
pub(crate) const API: &str = "0.10";

/// Adds the API 0.10 to the linker, next to the current version and older ones.
pub(crate) fn add_to_linker(linker: &mut Linker<State>) -> wasmtime::Result<()> {
    macro_rules! unchanged {
        ($($interface:ident = $name:literal),* $(,)?) => {
            $(
                current::$interface::add_to_linker_instance::<State, HasSelf<State>>(
                    &mut linker.instance(concat!("flux:plugin/", $name, "@0.10.0"))?,
                    |state| state,
                )?;
            )*
        };
    }
    unchanged!(
        log = "log",
        i18n = "i18n",
        commands = "commands",
        notifications = "notifications",
        dialogs = "dialogs",
        editors = "editors",
        project = "project",
        storage = "storage",
        settings = "settings",
        status_bar = "status-bar",
        ui = "ui",
        http = "http",
        server = "server",
        process = "process",
        terminal = "terminal",
        review = "review",
        git = "git",
        diagnostics = "diagnostics",
        secrets = "secrets",
        timers = "timers",
        system = "system",
        picker = "picker",
        links = "links",
        agents = "agents",
        agent = "agent",
        contexts = "contexts",
        service = "service",
        tools = "tools",
        agent_remote = "agent-remote",
        tasks = "tasks",
        automation = "automation",
        media = "media",
    );
    Ok(())
}

use bindings::flux::plugin as v10;

pub(crate) fn event(event: &Event) -> Option<v10::events::Event> {
    use v10::events::Event as Old;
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
        Event::AgentsChanged => Old::AgentsChanged,
        Event::AgentSession(value) => Old::AgentSession(value.clone()),
        Event::AgentSessionGone(value) => Old::AgentSessionGone(value.clone()),
        Event::AgentText(value) => Old::AgentText(value.clone()),
        Event::AgentSteps(value) => Old::AgentSteps(value.clone()),
        Event::AgentRequest(value) => Old::AgentRequest(value.clone()),
        Event::AgentResolved(value) => Old::AgentResolved(value.clone()),
        Event::AgentTurnEnded(value) => Old::AgentTurnEnded(value.clone()),
        Event::AgentFailed(value) => Old::AgentFailed(value.clone()),
        Event::AgentLimits(value) => Old::AgentLimits(value.clone()),
        Event::AgentRegion(value) => Old::AgentRegion(value.clone()),
        Event::SystemChanged(value) => Old::SystemChanged(*value),
        Event::AgentAction(value) => Old::AgentAction(value.clone()),
        Event::TaskQuery(value) => Old::TaskQuery(value.clone()),
        Event::TriggersChanged(value) => Old::TriggersChanged(value.clone()),
        Event::FlowApproval(value) => Old::FlowApproval(value.clone()),
        Event::FlowApprovalResolved(value) => Old::FlowApprovalResolved(value.clone()),
        Event::FlowNotice(value) => Old::FlowNotice(value.clone()),
        Event::FlowsChanged => Old::FlowsChanged,
        Event::AgentImages(_) => return None,
    })
}

fn ui_input(input: &UiInput) -> v10::events::UiInput {
    use v10::events::UiEvent as Old;
    v10::events::UiInput {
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
