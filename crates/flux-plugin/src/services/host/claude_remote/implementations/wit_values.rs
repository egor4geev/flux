//! The remote-work values as the WIT's, and the events posted to the instances that watch.

use crate::api::events::Event;
use crate::api::{agent_remote as wit, agents as wit_agents};
use crate::claude_remote::{
    AgentInfo, AgentRegion, Limits, PermissionRequest, RegionState, RemoteAnswer, RemoteContext,
    RemoteEvent, RemoteMode, RemoteProject, RemoteQuestion, RemoteRequest, RemoteSession,
    RemoteSteps, RequestKind, RollbackCheck, SessionState, SystemEvent, TranscriptItem,
    TurnSummary, UsageGroup,
};

pub(in crate::services::host::claude_remote) fn agent_info(
    info: AgentInfo,
) -> wit_agents::AgentInfo {
    wit_agents::AgentInfo {
        id: info.id,
        name: info.name,
        full_name: info.full_name,
        icon: info.icon,
        enabled: info.enabled,
        ready: info.ready,
        is_default: info.is_default,
        supports_limits: info.supports_limits,
    }
}

// --- The app's values out, the plugin's in ---

/// An event of the app for the plugin's queue; none for one that goes another way (a pult's
/// action through [`crate::claude_remote::send_to`] — `broadcast` drops it).
pub(crate) fn event(event: RemoteEvent) -> Option<Event> {
    Some(match event {
        RemoteEvent::Session(value) => Event::AgentSession(session(*value)),
        RemoteEvent::SessionGone(id) => Event::AgentSessionGone(id),
        RemoteEvent::Text {
            session,
            message,
            text,
            done,
        } => Event::AgentText(wit::TextUpdate {
            session,
            message,
            text,
            done,
        }),
        RemoteEvent::Images { session, images } => Event::AgentImages((
            session,
            images
                .into_iter()
                .map(|image| wit::AgentImage {
                    media_type: image.media_type,
                    data: image.data,
                    caption: image.caption,
                    filename: image.filename,
                })
                .collect(),
        )),
        RemoteEvent::Steps { session, steps } => Event::AgentSteps((session, self::steps(steps))),
        RemoteEvent::Request { session, request } => {
            Event::AgentRequest((session, self::request(request)))
        }
        RemoteEvent::Resolved { session, request } => Event::AgentResolved((session, request)),
        RemoteEvent::TurnEnded { session, summary } => {
            Event::AgentTurnEnded((session, turn_summary(summary)))
        }
        RemoteEvent::Failed { session, error } => Event::AgentFailed((session, error)),
        RemoteEvent::Limits(value) => Event::AgentLimits(limits(value)),
        RemoteEvent::Region(value) => Event::AgentRegion(agent_region(value)),
        RemoteEvent::System(value) => Event::SystemChanged(match value {
            SystemEvent::ScreenLocked => wit::SystemEvent::ScreenLocked,
            SystemEvent::ScreenUnlocked => wit::SystemEvent::ScreenUnlocked,
            SystemEvent::WillSleep => wit::SystemEvent::WillSleep,
            SystemEvent::DidWake => wit::SystemEvent::DidWake,
            SystemEvent::Power(true) => wit::SystemEvent::OnPower,
            SystemEvent::Power(false) => wit::SystemEvent::OnBattery,
        }),
        RemoteEvent::Action { session, action } => Event::AgentAction((session, action)),
    })
}

/// [`event`] for [`crate::claude_remote::broadcast`]: everything but a pult's action.
pub(crate) fn broadcast_event(remote: RemoteEvent) -> Option<Event> {
    match remote {
        RemoteEvent::Action { .. } => None,
        other => event(other),
    }
}

fn context(ctx: RemoteContext) -> wit::ContextUsage {
    wit::ContextUsage {
        used: ctx.used,
        max: ctx.max,
        percent: ctx.percent,
    }
}

pub(in crate::services::host::claude_remote) fn session(session: RemoteSession) -> wit::Session {
    wit::Session {
        id: session.id,
        agent: session.agent,
        agent_name: session.agent_name,
        project: session.project,
        title: session.title,
        state: match session.state {
            SessionState::Starting => wit::SessionState::Starting,
            SessionState::Working => wit::SessionState::Working,
            SessionState::Waiting => wit::SessionState::Waiting,
            SessionState::Idle => wit::SessionState::Idle,
            SessionState::Unloaded => wit::SessionState::Unloaded,
        },
        activity: session.activity,
        mode: mode(session.mode),
        window: session.window,
        updated: session.updated,
        request: session.request.map(request),
        unseen: session.unseen,
        context: session.context.map(context),
        model: session.model,
    }
}

fn mode(mode: RemoteMode) -> wit::Mode {
    match mode {
        RemoteMode::Ask => wit::Mode::Ask,
        RemoteMode::AcceptEdits => wit::Mode::AcceptEdits,
        RemoteMode::Plan => wit::Mode::Plan,
        RemoteMode::Bypass => wit::Mode::Bypass,
        RemoteMode::Other => wit::Mode::Other,
    }
}

pub(in crate::services::host::claude_remote) fn from_mode(mode: wit::Mode) -> RemoteMode {
    match mode {
        wit::Mode::Ask => RemoteMode::Ask,
        wit::Mode::AcceptEdits => RemoteMode::AcceptEdits,
        wit::Mode::Plan => RemoteMode::Plan,
        wit::Mode::Bypass => RemoteMode::Bypass,
        wit::Mode::Other => RemoteMode::Other,
    }
}

fn request(request: RemoteRequest) -> wit::Request {
    wit::Request {
        id: request.id,
        kind: match request.kind {
            RequestKind::Permission(PermissionRequest {
                title,
                tool,
                subject,
                diff,
                choices,
            }) => wit::RequestKind::Permission(wit::PermissionRequest {
                title,
                tool,
                subject,
                diff,
                choices,
            }),
            RequestKind::Questions(questions) => {
                wit::RequestKind::Questions(questions.into_iter().map(question).collect())
            }
            RequestKind::Plan(plan) => wit::RequestKind::Plan(plan),
        },
    }
}

fn question(question: RemoteQuestion) -> wit::Question {
    wit::Question {
        question: question.question,
        header: question.header,
        options: question
            .options
            .into_iter()
            .map(|(label, description)| wit::QuestionOption { label, description })
            .collect(),
        multi_select: question.multi_select,
    }
}

pub(in crate::services::host::claude_remote) fn answer(response: wit::Response) -> RemoteAnswer {
    match response {
        wit::Response::Allow(choice) => RemoteAnswer::Allow { choice },
        wit::Response::Deny(message) => RemoteAnswer::Deny { message },
        wit::Response::Answers(answers) => RemoteAnswer::Answers(answers),
        wit::Response::ApprovePlan(accept_edits) => RemoteAnswer::ApprovePlan { accept_edits },
        wit::Response::KeepPlanning(feedback) => RemoteAnswer::KeepPlanning(feedback),
    }
}

fn turn_summary(summary: TurnSummary) -> wit::TurnSummary {
    wit::TurnSummary {
        turn: summary.turn,
        files: summary
            .files
            .into_iter()
            .map(|file| wit::TurnFile {
                path: file.path,
                added: file.added,
                removed: file.removed,
                created: file.created,
            })
            .collect(),
        failed: summary.failed,
        text: summary.text,
        seconds: summary.seconds,
        context: summary.context.map(context),
    }
}

fn steps(steps: RemoteSteps) -> wit::Steps {
    wit::Steps {
        group: steps.group,
        summary: steps.summary,
        lines: steps.lines,
        done: steps.done,
    }
}

pub(in crate::services::host::claude_remote) fn transcript_item(
    item: TranscriptItem,
) -> wit::TranscriptItem {
    wit::TranscriptItem {
        user: item.user,
        text: item.text,
    }
}

pub(in crate::services::host::claude_remote) fn rollback_check(
    check: RollbackCheck,
) -> wit::RollbackCheck {
    wit::RollbackCheck {
        files: check.files,
        changed_since: check.changed_since,
        created: check.created,
    }
}

fn usage_window(window: Option<(u8, i64)>) -> Option<wit::UsageWindow> {
    window.map(|(percent, resets_at)| wit::UsageWindow { percent, resets_at })
}

fn usage_group(group: UsageGroup) -> wit::UsageGroup {
    wit::UsageGroup {
        name: group.name,
        five_hour: usage_window(group.five_hour),
        seven_day: usage_window(group.seven_day),
    }
}

pub(in crate::services::host::claude_remote) fn limits(limits: Limits) -> wit::UsageLimits {
    wit::UsageLimits {
        agent: limits.agent,
        agent_name: limits.agent_name,
        five_hour: usage_window(limits.five_hour),
        seven_day: usage_window(limits.seven_day),
        rejected: limits.rejected,
        groups: limits.groups.into_iter().map(usage_group).collect(),
    }
}

pub(in crate::services::host::claude_remote) fn region(state: RegionState) -> wit::RegionState {
    match state {
        RegionState::Allowed => wit::RegionState::Allowed,
        RegionState::Checking => wit::RegionState::Checking,
        RegionState::Blocked { country, message } => wit::RegionState::Blocked((country, message)),
    }
}

pub(in crate::services::host::claude_remote) fn agent_region(
    value: AgentRegion,
) -> wit::AgentRegion {
    wit::AgentRegion {
        agent: value.agent,
        agent_name: value.agent_name,
        state: region(value.state),
    }
}

pub(in crate::services::host::claude_remote) fn project(project: RemoteProject) -> wit::Project {
    wit::Project {
        path: project.path,
        name: project.name,
        open: project.open,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::claude_remote::TurnFile;

    #[test]
    fn events_become_the_wits() {
        let ended = event(RemoteEvent::TurnEnded {
            session: "s1".into(),
            summary: TurnSummary {
                turn: 2,
                files: vec![TurnFile {
                    path: "src/main.rs".into(),
                    added: 3,
                    removed: 1,
                    created: false,
                }],
                failed: false,
                text: "Done".into(),
                seconds: 12,
                context: Some(RemoteContext {
                    used: 68_000,
                    max: 200_000,
                    percent: 34,
                }),
            },
        });
        match ended {
            Some(Event::AgentTurnEnded((session, summary))) => {
                assert_eq!(session, "s1");
                assert_eq!(summary.turn, 2);
                assert_eq!(summary.files[0].added, 3);
                assert_eq!(summary.context.as_ref().map(|c| c.percent), Some(34));
            }
            other => panic!("expected a turn's end, got {other:?}"),
        }
        assert_eq!(
            event(RemoteEvent::System(SystemEvent::Power(false))),
            Some(Event::SystemChanged(wit::SystemEvent::OnBattery))
        );
        assert_eq!(
            event(RemoteEvent::Region(AgentRegion {
                agent: "claude".into(),
                agent_name: "Claude".into(),
                state: RegionState::Blocked {
                    country: "XX".into(),
                    message: "No".into(),
                },
            })),
            Some(Event::AgentRegion(wit::AgentRegion {
                agent: "claude".into(),
                agent_name: "Claude".into(),
                state: wit::RegionState::Blocked(("XX".into(), "No".into())),
            }))
        );
        let action = RemoteEvent::Action {
            session: "s1".into(),
            action: "telegram".into(),
        };
        assert!(broadcast_event(action.clone()).is_none());
        assert_eq!(
            event(action),
            Some(Event::AgentAction(("s1".into(), "telegram".into())))
        );
    }

    #[test]
    fn a_request_keeps_its_choices() {
        let request = request(RemoteRequest {
            id: "r1".into(),
            kind: RequestKind::Questions(vec![RemoteQuestion {
                question: "Which?".into(),
                header: "Pick".into(),
                options: vec![("A".into(), "the first".into())],
                multi_select: true,
            }]),
        });
        match request.kind {
            wit::RequestKind::Questions(questions) => {
                assert_eq!(questions[0].options[0].label, "A");
                assert!(questions[0].multi_select);
            }
            other => panic!("expected questions, got {other:?}"),
        }
        assert_eq!(
            answer(wit::Response::Allow(Some("session".into()))),
            RemoteAnswer::Allow {
                choice: Some("session".into())
            }
        );
    }
}
