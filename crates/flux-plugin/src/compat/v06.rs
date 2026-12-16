//! Plugins built for the API 0.6 (`wit/v0.6`): Flux runs them with the code of the current
//! version (0.7), as [`super`] does for 0.2, [`super::v03`] for 0.3, and [`super::v05`] for 0.5.
//!
//! - Every interface unchanged between 0.6 and 0.7 is answered directly by the current
//!   implementations under the 0.6 names (`with`) — no conversions.
//! - `claude` delegates to `agent` (opening a session at the default agent).
//! - `claude-remote` delegates to `agent-remote` (dropping 0.7's per-agent fields, context usage,
//!   model, and quota groups).
//! - `tasks` delegates to 0.7's `tasks` (filling `agent: None` in and dropping `agent` out).
//! - `events` converts `Agent*` events back to 0.6's `Claude*` variants and drops `AgentsChanged`.

use wasmtime::component::{HasSelf, Linker};

use crate::api::bindings::flux::plugin as current;
use crate::api::events::{Event, UiEvent, UiInput};
use crate::runtime::State;

/// The bindings of the API 0.6: the exports of a 0.6 component, plus `claude`, `claude-remote`,
/// `tasks`, and `events`; everything else shares the 0.7 types directly via `with`.
pub(crate) mod bindings {
    wasmtime::component::bindgen!({
        path: "wit/v0.6",
        world: "plugin",
        with: {
            "flux:plugin/types@0.6.0": crate::api::bindings::flux::plugin::types,
            "flux:plugin/log@0.6.0": crate::api::bindings::flux::plugin::log,
            "flux:plugin/i18n@0.6.0": crate::api::i18n,
            "flux:plugin/commands@0.6.0": crate::api::bindings::flux::plugin::commands,
            "flux:plugin/notifications@0.6.0": crate::api::bindings::flux::plugin::notifications,
            "flux:plugin/dialogs@0.6.0": crate::api::bindings::flux::plugin::dialogs,
            "flux:plugin/editors@0.6.0": crate::api::bindings::flux::plugin::editors,
            "flux:plugin/project@0.6.0": crate::api::bindings::flux::plugin::project,
            "flux:plugin/storage@0.6.0": crate::api::bindings::flux::plugin::storage,
            "flux:plugin/settings@0.6.0": crate::api::bindings::flux::plugin::settings,
            "flux:plugin/status-bar@0.6.0": crate::api::bindings::flux::plugin::status_bar,
            "flux:plugin/ui@0.6.0": crate::api::bindings::flux::plugin::ui,
            "flux:plugin/http@0.6.0": crate::api::bindings::flux::plugin::http,
            "flux:plugin/server@0.6.0": crate::api::bindings::flux::plugin::server,
            "flux:plugin/process@0.6.0": crate::api::bindings::flux::plugin::process,
            "flux:plugin/terminal@0.6.0": crate::api::bindings::flux::plugin::terminal,
            "flux:plugin/review@0.6.0": crate::api::bindings::flux::plugin::review,
            "flux:plugin/git@0.6.0": crate::api::bindings::flux::plugin::git,
            "flux:plugin/diagnostics@0.6.0": crate::api::bindings::flux::plugin::diagnostics,
            "flux:plugin/secrets@0.6.0": crate::api::bindings::flux::plugin::secrets,
            "flux:plugin/timers@0.6.0": crate::api::bindings::flux::plugin::timers,
            "flux:plugin/system@0.6.0": crate::api::bindings::flux::plugin::system,
            "flux:plugin/picker@0.6.0": crate::api::bindings::flux::plugin::picker,
            "flux:plugin/links@0.6.0": crate::api::bindings::flux::plugin::links,
            "flux:plugin/contexts@0.6.0": crate::api::bindings::flux::plugin::contexts,
            "flux:plugin/service@0.6.0": crate::api::bindings::flux::plugin::service,
            "flux:plugin/tools@0.6.0": crate::api::bindings::flux::plugin::tools,
        },
    });
}

use bindings::flux::plugin as v6;

/// The version this module answers.
pub(crate) const API: &str = "0.6";

/// Adds the API 0.6 to the linker, next to the current version and the older ones.
pub(crate) fn add_to_linker(linker: &mut Linker<State>) -> wasmtime::Result<()> {
    macro_rules! unchanged {
        ($($interface:ident = $name:literal),* $(,)?) => {
            $(
                current::$interface::add_to_linker_instance::<State, HasSelf<State>>(
                    &mut linker.instance(concat!("flux:plugin/", $name, "@0.6.0"))?,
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
        contexts = "contexts",
        service = "service",
        tools = "tools",
    );
    v6::claude::add_to_linker::<State, HasSelf<State>>(linker, |state| state)?;
    v6::claude_remote::add_to_linker::<State, HasSelf<State>>(linker, |state| state)?;
    v6::tasks::add_to_linker::<State, HasSelf<State>>(linker, |state| state)
}

// --- `claude` → `agent` (default agent) ---

impl v6::claude::Host for State {
    /// At the default agent. Its id may be empty for a draft (`send` off) of an agent that gives
    /// the id with the first message (Gemini): starting the agent to get one would leave an empty
    /// conversation in its history, and an error would hide the draft that did open.
    fn new_session(&mut self, spec: v6::claude::SessionSpec) -> Result<String, String> {
        current::agent::Host::new_session(
            self,
            current::agent::SessionSpec {
                agent: None,
                title: spec.title,
                attachments: spec
                    .attachments
                    .into_iter()
                    .map(|attachment| current::agent::Attachment {
                        label: attachment.label,
                        markdown: attachment.markdown,
                    })
                    .collect(),
                prompt: spec.prompt,
                send: spec.send,
                plan_mode: spec.plan_mode,
            },
        )
    }
}

// --- `claude-remote` → `agent-remote` ---

impl v6::claude_remote::Host for State {
    fn watch(&mut self, on: bool) -> Result<(), String> {
        current::agent_remote::Host::watch(self, on)
    }

    fn sessions(&mut self) -> Result<Vec<v6::claude_remote::Session>, String> {
        current::agent_remote::Host::sessions(self)
            .map(|list| list.into_iter().map(to_v6_session).collect())
    }

    fn transcript(
        &mut self,
        session: String,
        count: u32,
    ) -> Result<Vec<v6::claude_remote::TranscriptItem>, String> {
        current::agent_remote::Host::transcript(self, session, count).map(|items| {
            items
                .into_iter()
                .map(|item| v6::claude_remote::TranscriptItem {
                    user: item.user,
                    text: item.text,
                })
                .collect()
        })
    }

    fn send(&mut self, session: String, text: String, images: Vec<String>) -> Result<(), String> {
        current::agent_remote::Host::send(self, session, text, images)
    }

    fn answer(
        &mut self,
        session: String,
        request: String,
        response: v6::claude_remote::Response,
    ) -> Result<(), String> {
        current::agent_remote::Host::answer(self, session, request, from_v6_response(response))
    }

    fn interrupt(&mut self, session: String) -> Result<(), String> {
        current::agent_remote::Host::interrupt(self, session)
    }

    fn set_mode(&mut self, session: String, mode: v6::claude_remote::Mode) -> Result<(), String> {
        current::agent_remote::Host::set_mode(self, session, from_v6_mode(mode))
    }

    fn rename(&mut self, session: String, title: String) -> Result<(), String> {
        current::agent_remote::Host::rename(self, session, title)
    }

    fn close(&mut self, session: String) -> Result<(), String> {
        current::agent_remote::Host::close(self, session)
    }

    fn new_session(&mut self, spec: v6::claude_remote::NewSessionSpec) -> Result<String, String> {
        current::agent_remote::Host::new_session(
            self,
            current::agent_remote::NewSessionSpec {
                agent: None,
                project: spec.project,
                title: spec.title,
                prompt: spec.prompt,
                attachments: spec.attachments,
                images: spec.images,
                mode: from_v6_mode(spec.mode),
            },
        )
    }

    fn turn_diff(&mut self, session: String, turn: Option<u32>) -> Result<String, String> {
        current::agent_remote::Host::turn_diff(self, session, turn)
    }

    fn check_rollback(
        &mut self,
        session: String,
        turn: Option<u32>,
    ) -> Result<v6::claude_remote::RollbackCheck, String> {
        current::agent_remote::Host::check_rollback(self, session, turn).map(|check| {
            v6::claude_remote::RollbackCheck {
                files: check.files,
                changed_since: check.changed_since,
                created: check.created,
            }
        })
    }

    fn rollback(&mut self, session: String, turn: Option<u32>) -> Result<(), String> {
        current::agent_remote::Host::rollback(self, session, turn)
    }

    fn limits(&mut self) -> Result<v6::claude_remote::UsageLimits, String> {
        current::agent_remote::Host::limits(self, None).map(to_v6_limits)
    }

    fn region(&mut self, check_again: bool) -> Result<v6::claude_remote::RegionState, String> {
        current::agent_remote::Host::region(self, None, check_again).map(to_v6_region)
    }

    fn projects(&mut self) -> Result<Vec<v6::claude_remote::Project>, String> {
        current::agent_remote::Host::projects(self).map(|list| {
            list.into_iter()
                .map(|p| v6::claude_remote::Project {
                    path: p.path,
                    name: p.name,
                    open: p.open,
                })
                .collect()
        })
    }

    fn set_awake(&mut self, mode: v6::claude_remote::Awake) -> Result<(), String> {
        let mode = match mode {
            v6::claude_remote::Awake::Off => current::agent_remote::Awake::Off,
            v6::claude_remote::Awake::Always => current::agent_remote::Awake::Always,
            v6::claude_remote::Awake::OnPower => current::agent_remote::Awake::OnPower,
        };
        current::agent_remote::Host::set_awake(self, mode)
    }

    fn system_status(&mut self) -> Result<v6::claude_remote::SystemState, String> {
        current::agent_remote::Host::system_status(self).map(|s| v6::claude_remote::SystemState {
            screen_locked: s.screen_locked,
            on_power: s.on_power,
        })
    }
}

// --- `tasks` (0.6 without `agent` field on `task-action` / `task-run`) ---

impl v6::tasks::Host for State {
    fn find(&mut self, query: v6::tasks::Query) -> Result<Vec<v6::tasks::Task>, String> {
        current::tasks::Host::find(self, from_v6_query(query))
            .map(|list| list.into_iter().map(to_v6_task).collect())
    }

    fn respond(&mut self, id: u64, tasks: Result<Vec<v6::tasks::Task>, String>) {
        let tasks = tasks.map(|list| list.into_iter().map(from_v6_task).collect());
        current::tasks::Host::respond(self, id, tasks)
    }

    fn run(&mut self, run: v6::tasks::TaskRun) -> Result<v6::tasks::TaskStarted, String> {
        current::tasks::Host::run(self, from_v6_task_run(run)).map(|started| {
            v6::tasks::TaskStarted {
                session: started.session,
                notes: started.notes,
            }
        })
    }

    fn started(&mut self, id: u64, result: Result<v6::tasks::TaskStarted, String>) {
        let result = result.map(|started| current::tasks::TaskStarted {
            session: started.session,
            notes: started.notes,
        });
        current::tasks::Host::started(self, id, result)
    }
}

// --- Conversions ---

fn from_v6_mode(mode: v6::claude_remote::Mode) -> current::agent_remote::Mode {
    match mode {
        v6::claude_remote::Mode::Ask => current::agent_remote::Mode::Ask,
        v6::claude_remote::Mode::AcceptEdits => current::agent_remote::Mode::AcceptEdits,
        v6::claude_remote::Mode::Plan => current::agent_remote::Mode::Plan,
        v6::claude_remote::Mode::Bypass => current::agent_remote::Mode::Bypass,
        v6::claude_remote::Mode::Other => current::agent_remote::Mode::Other,
    }
}

fn to_v6_mode(mode: current::agent_remote::Mode) -> v6::claude_remote::Mode {
    match mode {
        current::agent_remote::Mode::Ask => v6::claude_remote::Mode::Ask,
        current::agent_remote::Mode::AcceptEdits => v6::claude_remote::Mode::AcceptEdits,
        current::agent_remote::Mode::Plan => v6::claude_remote::Mode::Plan,
        current::agent_remote::Mode::Bypass => v6::claude_remote::Mode::Bypass,
        current::agent_remote::Mode::Other => v6::claude_remote::Mode::Other,
    }
}

fn from_v6_response(response: v6::claude_remote::Response) -> current::agent_remote::Response {
    match response {
        v6::claude_remote::Response::Allow(c) => current::agent_remote::Response::Allow(c),
        v6::claude_remote::Response::Deny(m) => current::agent_remote::Response::Deny(m),
        v6::claude_remote::Response::Answers(a) => current::agent_remote::Response::Answers(a),
        v6::claude_remote::Response::ApprovePlan(b) => {
            current::agent_remote::Response::ApprovePlan(b)
        }
        v6::claude_remote::Response::KeepPlanning(f) => {
            current::agent_remote::Response::KeepPlanning(f)
        }
    }
}

fn to_v6_session(session: current::agent_remote::Session) -> v6::claude_remote::Session {
    v6::claude_remote::Session {
        id: session.id,
        project: session.project,
        title: session.title,
        state: match session.state {
            current::agent_remote::SessionState::Starting => {
                v6::claude_remote::SessionState::Starting
            }
            current::agent_remote::SessionState::Working => {
                v6::claude_remote::SessionState::Working
            }
            current::agent_remote::SessionState::Waiting => {
                v6::claude_remote::SessionState::Waiting
            }
            current::agent_remote::SessionState::Idle => v6::claude_remote::SessionState::Idle,
            current::agent_remote::SessionState::Unloaded => {
                v6::claude_remote::SessionState::Unloaded
            }
        },
        activity: session.activity,
        mode: to_v6_mode(session.mode),
        window: session.window,
        updated: session.updated,
        request: session.request.map(to_v6_request),
        unseen: session.unseen,
    }
}

fn to_v6_request(request: current::agent_remote::Request) -> v6::claude_remote::Request {
    v6::claude_remote::Request {
        id: request.id,
        kind: match request.kind {
            current::agent_remote::RequestKind::Permission(p) => {
                v6::claude_remote::RequestKind::Permission(v6::claude_remote::PermissionRequest {
                    title: p.title,
                    tool: p.tool,
                    subject: p.subject,
                    diff: p.diff,
                    choices: p.choices,
                })
            }
            current::agent_remote::RequestKind::Questions(qs) => {
                v6::claude_remote::RequestKind::Questions(
                    qs.into_iter()
                        .map(|q| v6::claude_remote::Question {
                            question: q.question,
                            header: q.header,
                            options: q
                                .options
                                .into_iter()
                                .map(|o| v6::claude_remote::QuestionOption {
                                    label: o.label,
                                    description: o.description,
                                })
                                .collect(),
                            multi_select: q.multi_select,
                        })
                        .collect(),
                )
            }
            current::agent_remote::RequestKind::Plan(p) => v6::claude_remote::RequestKind::Plan(p),
        },
    }
}

fn to_v6_steps(steps: current::agent_remote::Steps) -> v6::claude_remote::Steps {
    v6::claude_remote::Steps {
        group: steps.group,
        summary: steps.summary,
        lines: steps.lines,
        done: steps.done,
    }
}

fn to_v6_text(text: current::agent_remote::TextUpdate) -> v6::claude_remote::TextUpdate {
    v6::claude_remote::TextUpdate {
        session: text.session,
        message: text.message,
        text: text.text,
        done: text.done,
    }
}

fn to_v6_turn(summary: current::agent_remote::TurnSummary) -> v6::claude_remote::TurnSummary {
    v6::claude_remote::TurnSummary {
        turn: summary.turn,
        files: summary
            .files
            .into_iter()
            .map(|f| v6::claude_remote::TurnFile {
                path: f.path,
                added: f.added,
                removed: f.removed,
                created: f.created,
            })
            .collect(),
        failed: summary.failed,
        text: summary.text,
        seconds: summary.seconds,
    }
}

fn to_v6_window(
    window: Option<current::agent_remote::UsageWindow>,
) -> Option<v6::claude_remote::UsageWindow> {
    window.map(|w| v6::claude_remote::UsageWindow {
        percent: w.percent,
        resets_at: w.resets_at,
    })
}

fn to_v6_limits(limits: current::agent_remote::UsageLimits) -> v6::claude_remote::UsageLimits {
    v6::claude_remote::UsageLimits {
        five_hour: to_v6_window(limits.five_hour),
        seven_day: to_v6_window(limits.seven_day),
        rejected: limits.rejected,
    }
}

fn to_v6_region(state: current::agent_remote::RegionState) -> v6::claude_remote::RegionState {
    match state {
        current::agent_remote::RegionState::Allowed => v6::claude_remote::RegionState::Allowed,
        current::agent_remote::RegionState::Checking => v6::claude_remote::RegionState::Checking,
        current::agent_remote::RegionState::Blocked(b) => {
            v6::claude_remote::RegionState::Blocked(b)
        }
    }
}

fn to_v6_system_event(event: current::agent_remote::SystemEvent) -> v6::claude_remote::SystemEvent {
    match event {
        current::agent_remote::SystemEvent::ScreenLocked => {
            v6::claude_remote::SystemEvent::ScreenLocked
        }
        current::agent_remote::SystemEvent::ScreenUnlocked => {
            v6::claude_remote::SystemEvent::ScreenUnlocked
        }
        current::agent_remote::SystemEvent::WillSleep => v6::claude_remote::SystemEvent::WillSleep,
        current::agent_remote::SystemEvent::DidWake => v6::claude_remote::SystemEvent::DidWake,
        current::agent_remote::SystemEvent::OnPower => v6::claude_remote::SystemEvent::OnPower,
        current::agent_remote::SystemEvent::OnBattery => v6::claude_remote::SystemEvent::OnBattery,
    }
}

fn from_v6_task_run(run: v6::tasks::TaskRun) -> current::tasks::TaskRun {
    current::tasks::TaskRun {
        source: run.source,
        key: run.key,
        action: run.action,
        project: run.project,
        agent: None,
    }
}

fn to_v6_task_run(run: current::tasks::TaskRun) -> v6::tasks::TaskRun {
    v6::tasks::TaskRun {
        source: run.source,
        key: run.key,
        action: run.action,
        project: run.project,
    }
}

fn from_v6_query(query: v6::tasks::Query) -> current::tasks::Query {
    match query {
        v6::tasks::Query::Mine => current::tasks::Query::Mine,
        v6::tasks::Query::Search(s) => current::tasks::Query::Search(s),
        v6::tasks::Query::Get(k) => current::tasks::Query::Get(k),
        v6::tasks::Query::Run(r) => current::tasks::Query::Run(from_v6_task_run(r)),
    }
}

fn to_v6_query(query: current::tasks::Query) -> v6::tasks::Query {
    match query {
        current::tasks::Query::Mine => v6::tasks::Query::Mine,
        current::tasks::Query::Search(s) => v6::tasks::Query::Search(s),
        current::tasks::Query::Get(k) => v6::tasks::Query::Get(k),
        current::tasks::Query::Run(r) => v6::tasks::Query::Run(to_v6_task_run(r)),
    }
}

fn to_v6_task(task: current::tasks::Task) -> v6::tasks::Task {
    v6::tasks::Task {
        key: task.key,
        title: task.title,
        status: task.status,
        url: task.url,
        markdown: task.markdown,
        actions: task
            .actions
            .into_iter()
            .map(|a| v6::tasks::TaskAction {
                id: a.id,
                title: a.title,
                plan: a.plan,
                start: a.start,
            })
            .collect(),
        source: task.source,
    }
}

fn from_v6_task(task: v6::tasks::Task) -> current::tasks::Task {
    current::tasks::Task {
        key: task.key,
        title: task.title,
        status: task.status,
        url: task.url,
        markdown: task.markdown,
        actions: task
            .actions
            .into_iter()
            .map(|a| current::tasks::TaskAction {
                id: a.id,
                title: a.title,
                plan: a.plan,
                start: a.start,
                agent: None,
            })
            .collect(),
        source: task.source,
    }
}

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
