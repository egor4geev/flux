//! The interfaces whose types changed since 0.6: Claude, remote work and tasks, converted to the
//! current ones.

use crate::api::bindings::flux::plugin as current;
use crate::model::compat::v06::bindings::flux::plugin as v6;
use crate::runtime::State;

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

pub(in crate::model::compat::v06) fn to_v6_session(
    session: current::agent_remote::Session,
) -> v6::claude_remote::Session {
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

pub(in crate::model::compat::v06) fn to_v6_request(
    request: current::agent_remote::Request,
) -> v6::claude_remote::Request {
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

pub(in crate::model::compat::v06) fn to_v6_steps(
    steps: current::agent_remote::Steps,
) -> v6::claude_remote::Steps {
    v6::claude_remote::Steps {
        group: steps.group,
        summary: steps.summary,
        lines: steps.lines,
        done: steps.done,
    }
}

pub(in crate::model::compat::v06) fn to_v6_text(
    text: current::agent_remote::TextUpdate,
) -> v6::claude_remote::TextUpdate {
    v6::claude_remote::TextUpdate {
        session: text.session,
        message: text.message,
        text: text.text,
        done: text.done,
    }
}

pub(in crate::model::compat::v06) fn to_v6_turn(
    summary: current::agent_remote::TurnSummary,
) -> v6::claude_remote::TurnSummary {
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

pub(in crate::model::compat::v06) fn to_v6_limits(
    limits: current::agent_remote::UsageLimits,
) -> v6::claude_remote::UsageLimits {
    v6::claude_remote::UsageLimits {
        five_hour: to_v6_window(limits.five_hour),
        seven_day: to_v6_window(limits.seven_day),
        rejected: limits.rejected,
    }
}

pub(in crate::model::compat::v06) fn to_v6_region(
    state: current::agent_remote::RegionState,
) -> v6::claude_remote::RegionState {
    match state {
        current::agent_remote::RegionState::Allowed => v6::claude_remote::RegionState::Allowed,
        current::agent_remote::RegionState::Checking => v6::claude_remote::RegionState::Checking,
        current::agent_remote::RegionState::Blocked(b) => {
            v6::claude_remote::RegionState::Blocked(b)
        }
    }
}

pub(in crate::model::compat::v06) fn to_v6_system_event(
    event: current::agent_remote::SystemEvent,
) -> v6::claude_remote::SystemEvent {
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

pub(in crate::model::compat::v06) fn to_v6_query(query: current::tasks::Query) -> v6::tasks::Query {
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
