//! Derives the progress strip's pure [`ProgressSnapshot`] from the session, explicit overrides,
//! and board state.

use std::time::{Duration, Instant};

use flux_agent::Session;
use flux_agent::session::{Pending, PendingKind, Question, TaskItem, TaskStatus};
use flux_board::Placement;

use crate::model::cards::{is_run_card, recommended_options};
use crate::model::console::option_label;
use crate::model::progress::{
    BoardHint, ProgressAction, ProgressActionKind, ProgressOption, ProgressQuestion,
    ProgressSnapshot, ProgressState, ProgressStep, StepState, StripKind,
};
use crate::model::status::{GlanceState, activity, compact_elapsed, glance, phrase_for};
use flux_base::i18n::{tr, trf};

/// After this much silence during a busy explicit override, show when it was last updated.
const SILENT_AFTER: Duration = Duration::from_secs(180);

/// Maximum options shown directly in the strip for a single-select session question.
const MAX_STRIP_OPTIONS: usize = 4;

/// Computes what the progress strip shows right now.
pub fn derive_snapshot(
    model: &Session,
    agent_name: &str,
    state: &ProgressState,
    board: BoardHint,
    card_step: &impl Fn(&str) -> usize,
    now: Instant,
) -> ProgressSnapshot {
    let override_data = state.override_data.as_ref().filter(|d| {
        d.question.is_some() || d.kind.is_none() || d.updated_at.is_some() || !model.is_working()
    });
    let steps = resolve_steps(model, override_data);
    let dismissed = state.dismissed.as_ref() == Some(&steps);
    let steps = if dismissed { Vec::new() } else { steps };
    let (question, strip_owns_pending_id, card_above_primary) =
        resolve_question(model, state, card_step);
    let glance = glance(model);
    let full_board = board.has_board && board.placement == Placement::Full;
    let show_board_button = board.wants_attention();
    let loud_primary = !board.is_open() && !card_above_primary;

    let (visible, kind, title, text, side) = resolve_summary(
        model,
        agent_name,
        &glance,
        override_data,
        &steps,
        question.as_ref(),
        board,
        now,
    );

    if !visible {
        return ProgressSnapshot::default();
    }

    let actions = build_actions(
        question.as_ref(),
        override_data,
        loud_primary,
        show_board_button,
        full_board,
    );
    let can_expand = !full_board && (steps.len() > 1 || question.is_some());
    let can_dismiss = !full_board
        && (kind == StripKind::Done || (kind == StripKind::Calm && override_data.is_some()))
        && question.is_none()
        && !show_board_button;

    ProgressSnapshot {
        visible: true,
        kind,
        title,
        text,
        side,
        steps,
        question,
        actions,
        can_expand,
        can_dismiss,
        loud_primary,
        full_board,
        show_board_button,
        strip_owns_pending_id,
    }
}

fn resolve_steps(
    model: &Session,
    override_data: Option<&crate::model::progress::ProgressOverride>,
) -> Vec<ProgressStep> {
    if let Some(steps) = override_data
        .and_then(|data| data.steps.as_ref())
        .filter(|steps| !steps.is_empty())
    {
        return steps.clone();
    }
    tasks_to_steps(&model.tasks)
}

fn tasks_to_steps(tasks: &[TaskItem]) -> Vec<ProgressStep> {
    tasks
        .iter()
        .map(|task| {
            let state = StepState::from(task.status);
            let note = match task.status {
                TaskStatus::InProgress => task
                    .active_form
                    .as_deref()
                    .map(str::trim)
                    .filter(|form| !form.is_empty() && *form != task.subject.trim())
                    .map(str::to_string),
                _ => None,
            };
            ProgressStep {
                name: task.subject.clone(),
                state,
                note,
                agent: None,
                target: None,
            }
        })
        .collect()
}

/// Picks the single highest-priority question: session pending first, then explicit board/MCP
/// question. Returns `(question, strip_owns_pending_id, card_above_has_primary_button)`.
fn resolve_question(
    model: &Session,
    state: &ProgressState,
    card_step: &impl Fn(&str) -> usize,
) -> (Option<ProgressQuestion>, Option<String>, bool) {
    if let Some(pending) = model.pending.last() {
        // With a run waiting to be allowed one card is open, and all the questions are cards.
        let question = simple_strip_question(pending, card_step(&pending.id));
        let question = question.filter(|_| !model.pending.iter().any(is_run_card));
        if let Some(question) = question {
            return (Some(question), Some(pending.id.clone()), false);
        }
        // Rich card (Tool / Edit / Plan / multi-select / previews) stays visible above the strip.
        return (None, None, true);
    }
    if let Some(question) = state
        .override_data
        .as_ref()
        .and_then(|data| data.question.as_ref())
        .filter(|q| !state.answered_custom_ids.contains(&q.id))
    {
        return (Some(question.clone()), None, false);
    }
    (None, None, false)
}

/// Whether `pending` is a single, single-select `AskUserQuestion` without code previews that the
/// strip can answer directly without duplicating a card above it.
fn simple_strip_question(pending: &Pending, step: usize) -> Option<ProgressQuestion> {
    let PendingKind::Questions(questions) = &pending.kind else {
        return None;
    };
    if questions.len() != 1 {
        return None;
    }
    let question: &Question = questions.get(step)?;
    if question.multi_select
        || question.options.is_empty()
        || question.options.len() > MAX_STRIP_OPTIONS
        || question.options.iter().any(|opt| opt.preview.is_some())
    {
        return None;
    }
    let recommended = recommended_options(question);
    let options = question
        .options
        .iter()
        .enumerate()
        .map(|(index, opt)| {
            let (label, _) = option_label(&opt.label);
            let description = opt.description.trim();
            ProgressOption {
                label: label.to_string(),
                description: (!description.is_empty()).then(|| description.to_string()),
                recommended: recommended.contains(&index),
            }
        })
        .collect();
    Some(ProgressQuestion {
        id: pending.id.clone(),
        text: question.question.clone(),
        options,
        allows_custom_answer: true,
        from_session: true,
    })
}

#[allow(clippy::too_many_arguments)]
fn resolve_summary(
    model: &Session,
    agent_name: &str,
    glance: &crate::model::status::Glance,
    override_data: Option<&crate::model::progress::ProgressOverride>,
    steps: &[ProgressStep],
    question: Option<&ProgressQuestion>,
    board: BoardHint,
    now: Instant,
) -> (bool, StripKind, Option<String>, String, Option<String>) {
    if let Some(question) = question {
        return (
            true,
            StripKind::Wait,
            Some(tr("Question").to_string()),
            question.text.clone(),
            None,
        );
    }
    if glance.state == GlanceState::Waiting || !model.pending.is_empty() {
        let rich_question_card = model
            .pending
            .last()
            .is_some_and(|pending| matches!(pending.kind, PendingKind::Questions(_)));
        if !rich_question_card {
            return (
                true,
                StripKind::Wait,
                None,
                phrase_for(model, agent_name, None).text,
                step_counter(steps),
            );
        }
        // Rich question card (multi-question, multi-select, >4 options, or previews) renders
        // directly above the strip: never duplicate "Asks: <question>" below it. Keep the strip
        // only if there are steps, an explicit override, or a board control to show.
        if let Some(data) = override_data {
            let kind = data.kind.unwrap_or(StripKind::Calm);
            let text = data
                .text
                .clone()
                .filter(|t| !t.is_empty())
                .or_else(|| running_step_text(steps))
                .unwrap_or_default();
            let side = stale_side(kind, data.updated_at, now)
                .or_else(|| data.side.clone())
                .or_else(|| step_counter(steps));
            return (true, kind, data.title.clone(), text, side);
        }
        return resolve_idle_summary(steps, board);
    }
    if let Some(data) = override_data {
        let kind = data.kind.unwrap_or(match glance.state {
            GlanceState::Working | GlanceState::Starting => StripKind::Busy,
            GlanceState::Failed => StripKind::Bad,
            _ => StripKind::Calm,
        });
        let text = data
            .text
            .clone()
            .filter(|t| !t.is_empty())
            .or_else(|| running_step_text(steps))
            .unwrap_or_else(|| activity(model, agent_name));
        let side = stale_side(kind, data.updated_at, now)
            .or_else(|| data.side.clone())
            .or_else(|| step_counter(steps));
        return (true, kind, data.title.clone(), text, side);
    }
    match glance.state {
        GlanceState::Waiting => (
            true,
            StripKind::Wait,
            None,
            phrase_for(model, agent_name, None).text,
            step_counter(steps),
        ),
        GlanceState::Working => {
            let text = running_step_text(steps).unwrap_or_else(|| activity(model, agent_name));
            let side = step_counter(steps)
                .or_else(|| glance.since.map(|since| compact_elapsed(since.elapsed())));
            (true, StripKind::Busy, None, text, side)
        }
        GlanceState::Starting => (
            true,
            StripKind::Busy,
            None,
            tr("Starting…").to_string(),
            step_counter(steps),
        ),
        GlanceState::Failed => (
            true,
            StripKind::Bad,
            None,
            tr("Stopped with an error").to_string(),
            step_counter(steps),
        ),
        GlanceState::Idle | GlanceState::Stopped => resolve_idle_summary(steps, board),
    }
}

fn resolve_idle_summary(
    steps: &[ProgressStep],
    board: BoardHint,
) -> (bool, StripKind, Option<String>, String, Option<String>) {
    if !steps.is_empty() {
        let all_done = steps.iter().all(|s| s.state == StepState::Done);
        if all_done {
            return (
                true,
                StripKind::Done,
                None,
                tr("All steps done").to_string(),
                step_counter(steps),
            );
        }
        let text = running_step_text(steps)
            .or_else(|| {
                steps
                    .iter()
                    .find(|s| s.state == StepState::Next)
                    .map(|s| s.name.clone())
            })
            .unwrap_or_else(|| tr("Tasks").to_string());
        return (true, StripKind::Calm, None, text, step_counter(steps));
    }
    if board.wants_attention() {
        return (
            true,
            StripKind::Calm,
            None,
            tr("Updated on the board").to_string(),
            None,
        );
    }
    if board.has_board && board.placement == Placement::Full {
        return (true, StripKind::Calm, None, String::new(), None);
    }
    (false, StripKind::Calm, None, String::new(), None)
}

fn running_step_text(steps: &[ProgressStep]) -> Option<String> {
    steps
        .iter()
        .find(|step| step.state == StepState::Run)
        .map(|step| step.note.clone().unwrap_or_else(|| step.name.clone()))
}

fn step_counter(steps: &[ProgressStep]) -> Option<String> {
    if steps.is_empty() {
        return None;
    }
    let done = steps
        .iter()
        .filter(|step| step.state == StepState::Done)
        .count();
    Some(format!("{done}/{}", steps.len()))
}

fn stale_side(kind: StripKind, updated_at: Option<Instant>, now: Instant) -> Option<String> {
    if kind != StripKind::Busy {
        return None;
    }
    let elapsed = now.saturating_duration_since(updated_at?);
    if elapsed < SILENT_AFTER {
        return None;
    }
    let minutes = elapsed.as_secs() / 60;
    Some(trf("updated {0} min ago", &[&minutes]))
}

fn build_actions(
    question: Option<&ProgressQuestion>,
    override_data: Option<&crate::model::progress::ProgressOverride>,
    loud_primary: bool,
    show_board_button: bool,
    full_board: bool,
) -> Vec<ProgressAction> {
    let mut actions = Vec::new();
    if let Some(question) = question {
        let primary_index = question.options.iter().position(|opt| opt.recommended);
        for (index, opt) in question.options.iter().enumerate() {
            let kind = if question.from_session {
                ProgressActionKind::PendingOption {
                    pending_id: question.id.clone(),
                    index,
                }
            } else {
                ProgressActionKind::CustomOption {
                    question_id: question.id.clone(),
                    index,
                }
            };
            actions.push(ProgressAction {
                label: opt.label.clone(),
                primary: loud_primary && primary_index == Some(index),
                kind,
                wide_only: true,
                board_look: false,
            });
        }
    } else if let Some(data) = override_data {
        for (index, action) in data.actions.iter().take(2).enumerate() {
            actions.push(ProgressAction {
                label: action.label.clone(),
                primary: loud_primary && action.primary,
                kind: ProgressActionKind::CustomAction(index),
                wide_only: false,
                board_look: false,
            });
        }
    }
    if show_board_button {
        actions.push(ProgressAction {
            label: tr("Show on board").to_string(),
            primary: false,
            kind: ProgressActionKind::ShowBoard,
            wide_only: false,
            board_look: true,
        });
    }
    if full_board {
        actions.push(ProgressAction {
            label: tr("Back to chat").to_string(),
            primary: false,
            kind: ProgressActionKind::ReturnToChat,
            wide_only: false,
            board_look: false,
        });
    }
    actions
}

#[cfg(test)]
mod tests {
    use super::*;
    use flux_agent::session::{Pending, PendingKind, Question, QuestionOption, TurnSummary};
    use flux_agent::{Activity, AgentId, Entry, EntryKind, Status};
    use flux_board::{Deck, Document};
    use serde_json::Value;
    use std::path::PathBuf;

    fn session() -> Session {
        let mut s = Session::new(AgentId::from("claude"), PathBuf::from("/project"));
        s.status = Status::Idle;
        s
    }

    fn task(id: &str, subject: &str, status: TaskStatus, active: Option<&str>) -> TaskItem {
        TaskItem {
            id: id.into(),
            subject: subject.into(),
            active_form: active.map(str::to_string),
            status,
        }
    }

    fn pending_question(id: &str, multi: bool) -> Pending {
        Pending {
            id: id.into(),
            tool_use_id: format!("tool-{id}"),
            tool: "AskUserQuestion".into(),
            display_name: "AskUserQuestion".into(),
            description: None,
            input: Value::Null,
            suggestions: Vec::new(),
            permission_options: Vec::new(),
            blocked_path: None,
            reason: None,
            default_to_no: false,
            suppress_always_allow: false,
            from_agent: false,
            kind: PendingKind::Questions(vec![Question {
                question: "Which engine?".into(),
                header: "Engine".into(),
                options: vec![
                    QuestionOption {
                        value: "system".into(),
                        label: "System WebView (Recommended)".into(),
                        description: "Keeps the app small".into(),
                        preview: None,
                    },
                    QuestionOption {
                        value: "bundled".into(),
                        label: "Bundled engine".into(),
                        description: "Identical everywhere".into(),
                        preview: None,
                    },
                ],
                multi_select: multi,
            }]),
        }
    }

    #[test]
    fn empty_idle_chat_hides_strip() {
        let model = session();
        let state = ProgressState::default();
        let snap = derive_snapshot(
            &model,
            "Claude",
            &state,
            BoardHint::none(),
            &|_| 0,
            Instant::now(),
        );
        assert!(!snap.visible);
    }

    #[test]
    fn working_session_always_shows_activity_and_tasks() {
        let mut model = session();
        model.status = Status::Working {
            activity: Activity::Thinking { tokens: 0 },
            since: Instant::now(),
        };
        let state = ProgressState::default();
        let snap = derive_snapshot(
            &model,
            "Claude",
            &state,
            BoardHint::none(),
            &|_| 0,
            Instant::now(),
        );
        assert!(snap.visible);
        assert_eq!(snap.kind, StripKind::Busy);
        assert!(!snap.text.is_empty());

        model.tasks = vec![
            task("1", "Probe Mac", TaskStatus::Completed, None),
            task(
                "2",
                "Build strip",
                TaskStatus::InProgress,
                Some("Building strip"),
            ),
            task("3", "Run tests", TaskStatus::Pending, None),
        ];
        let snap = derive_snapshot(
            &model,
            "Claude",
            &state,
            BoardHint::none(),
            &|_| 0,
            Instant::now(),
        );
        assert_eq!(snap.steps.len(), 3);
        assert_eq!(snap.text, "Building strip");
        assert_eq!(snap.side.as_deref(), Some("1/3"));
        assert!(snap.can_expand);
    }

    #[test]
    fn completed_tasks_show_done_and_can_be_dismissed_until_they_change() {
        let mut model = session();
        model.tasks = vec![
            task("1", "Step 1", TaskStatus::Completed, None),
            task("2", "Step 2", TaskStatus::Completed, None),
        ];
        let mut state = ProgressState::default();
        let snap = derive_snapshot(
            &model,
            "Claude",
            &state,
            BoardHint::none(),
            &|_| 0,
            Instant::now(),
        );
        assert!(snap.visible);
        assert_eq!(snap.kind, StripKind::Done);
        assert!(snap.can_dismiss);

        state.dismiss(snap.steps.clone());
        let hidden = derive_snapshot(
            &model,
            "Claude",
            &state,
            BoardHint::none(),
            &|_| 0,
            Instant::now(),
        );
        assert!(!hidden.visible);

        // Another turn doesn't bring it back, not even while the agent works.
        model.status = Status::Working {
            activity: Activity::Thinking { tokens: 0 },
            since: Instant::now(),
        };
        let working = derive_snapshot(
            &model,
            "Claude",
            &state,
            BoardHint::none(),
            &|_| 0,
            Instant::now(),
        );
        assert!(working.visible && working.steps.is_empty());

        // A new step does.
        model
            .tasks
            .push(task("3", "Step 3", TaskStatus::InProgress, None));
        let back = derive_snapshot(
            &model,
            "Claude",
            &state,
            BoardHint::none(),
            &|_| 0,
            Instant::now(),
        );
        assert_eq!(back.steps.len(), 3);
    }

    #[test]
    fn single_select_question_is_owned_by_strip_and_respects_single_blue_button() {
        let mut model = session();
        model.pending.push(pending_question("q1", false));
        let state = ProgressState::default();

        // No board open → primary button is loud (blue).
        let snap = derive_snapshot(
            &model,
            "Claude",
            &state,
            BoardHint::none(),
            &|_| 0,
            Instant::now(),
        );
        assert!(snap.visible);
        assert_eq!(snap.kind, StripKind::Wait);
        assert_eq!(snap.strip_owns_pending_id.as_deref(), Some("q1"));
        assert!(snap.loud_primary);
        assert_eq!(snap.actions.len(), 2);
        assert!(snap.actions[0].primary);
        assert!(!snap.actions[1].primary);

        // Board open on side → same question is quiet (no second blue button).
        let mut deck = Deck::default();
        deck.show(
            "plan".into(),
            "Plan".into(),
            Document::new("<p>Plan</p>".into(), Value::Null).unwrap(),
            true,
            true,
        )
        .unwrap();
        let board = BoardHint::from_deck(&deck);
        let quiet = derive_snapshot(&model, "Claude", &state, board, &|_| 0, Instant::now());
        assert!(!quiet.loud_primary);
        assert!(quiet.actions.iter().all(|a| !a.primary));
    }

    #[test]
    fn a_question_beside_a_waiting_run_is_a_card() {
        let mut model = session();
        let mut run = pending_question("run", false);
        run.tool = "run_execute".into();
        run.kind = PendingKind::Tool;
        model.pending = vec![run, pending_question("q1", false)];
        let (state, board) = (ProgressState::default(), BoardHint::none());
        let owner = |model: &Session| {
            derive_snapshot(model, "Claude", &state, board, &|_| 0, Instant::now())
                .strip_owns_pending_id
        };
        assert_eq!(owner(&model), None);
        model.pending.remove(0);
        assert_eq!(owner(&model).as_deref(), Some("q1"));
    }

    #[test]
    fn multi_select_question_keeps_card_above_without_duplicating_strip() {
        let mut model = session();
        model.pending.push(pending_question("q2", true));
        let state = ProgressState::default();
        let snap = derive_snapshot(
            &model,
            "Claude",
            &state,
            BoardHint::none(),
            &|_| 0,
            Instant::now(),
        );
        // Without tasks or board controls, the strip hides so it doesn't repeat "Asks: …".
        assert!(!snap.visible);
        assert_eq!(snap.strip_owns_pending_id, None);

        // With tasks present, the strip shows the tasks (not the question text) and mutes primary.
        model.tasks = vec![
            task("1", "Probe Mac", TaskStatus::Completed, None),
            task(
                "2",
                "Build strip",
                TaskStatus::InProgress,
                Some("Building strip"),
            ),
        ];
        let with_tasks = derive_snapshot(
            &model,
            "Claude",
            &state,
            BoardHint::none(),
            &|_| 0,
            Instant::now(),
        );
        assert!(with_tasks.visible);
        assert_eq!(with_tasks.text, "Building strip");
        assert_eq!(with_tasks.strip_owns_pending_id, None);
        assert!(!with_tasks.loud_primary);
    }

    #[test]
    fn question_without_recommended_marker_never_invents_primary_option() {
        let mut model = session();
        let mut plain = pending_question("q-plain", false);
        if let PendingKind::Questions(qs) = &mut plain.kind {
            qs[0].options[0].label = "System WebView".into();
        }
        model.pending.push(plain);
        let snap = derive_snapshot(
            &model,
            "Claude",
            &ProgressState::default(),
            BoardHint::none(),
            &|_| 0,
            Instant::now(),
        );
        assert!(snap.visible);
        assert!(snap.actions.iter().all(|a| !a.primary));

        // Prefix "(Recommended)" is detected and promoted without mutating the underlying option.
        let mut prefix = pending_question("q-prefix", false);
        if let PendingKind::Questions(qs) = &mut prefix.kind {
            qs[0].options[0].label = "Option A".into();
            qs[0].options[1].label = "(Recommended) Option B".into();
        }
        model.pending = vec![prefix];
        let snap = derive_snapshot(
            &model,
            "Claude",
            &ProgressState::default(),
            BoardHint::none(),
            &|_| 0,
            Instant::now(),
        );
        assert!(!snap.actions[0].primary);
        assert!(snap.actions[1].primary);
        assert_eq!(snap.actions[1].label, "Option B");
    }

    #[test]
    fn hidden_board_with_news_adds_show_on_board_button() {
        let model = session();
        let state = ProgressState::default();
        let mut deck = Deck::default();
        deck.place(Placement::Hidden);
        deck.show(
            "plan".into(),
            "Plan".into(),
            Document::new("<p>Plan</p>".into(), Value::Null).unwrap(),
            true,
            true,
        )
        .unwrap();
        let board = BoardHint::from_deck(&deck);
        assert!(board.wants_attention());
        let snap = derive_snapshot(&model, "Claude", &state, board, &|_| 0, Instant::now());
        assert!(snap.visible);
        assert!(snap.show_board_button);
        assert!(
            snap.actions
                .iter()
                .any(|a| a.kind == ProgressActionKind::ShowBoard)
        );
    }

    #[test]
    fn custom_board_question_cannot_be_answered_twice() {
        let model = session();
        let mut state = ProgressState::default();
        let now = Instant::now();
        state.set_question(
            Some(ProgressQuestion {
                id: "board-q1".into(),
                text: "Take system WebView?".into(),
                options: vec![ProgressOption {
                    label: "Yes".into(),
                    description: None,
                    recommended: true,
                }],
                allows_custom_answer: false,
                from_session: false,
            }),
            now,
        );
        let before = derive_snapshot(&model, "Claude", &state, BoardHint::none(), &|_| 0, now);
        assert!(before.question.is_some());
        assert!(state.mark_custom_answered("board-q1"));
        assert!(!state.mark_custom_answered("board-q1"));
        let after = derive_snapshot(&model, "Claude", &state, BoardHint::none(), &|_| 0, now);
        assert!(after.question.is_none());
    }

    #[test]
    fn silent_busy_override_reports_minutes_since_update() {
        let model = session();
        let mut state = ProgressState::default();
        let start = Instant::now();
        state.set_override(
            crate::model::progress::ProgressOverride {
                kind: Some(StripKind::Busy),
                text: Some("Running builds".into()),
                ..Default::default()
            },
            true,
            start,
        );
        let later = start + Duration::from_secs(240);
        let snap = derive_snapshot(&model, "Claude", &state, BoardHint::none(), &|_| 0, later);
        assert_eq!(snap.side.as_deref(), Some("updated 4 min ago"));
    }

    #[test]
    fn full_board_placement_shows_return_to_chat_and_hides_drawer() {
        let model = session();
        let state = ProgressState::default();
        let mut deck = Deck::default();
        deck.show(
            "plan".into(),
            "Plan".into(),
            Document::new("<p>Plan</p>".into(), Value::Null).unwrap(),
            true,
            true,
        )
        .unwrap();
        deck.place(Placement::Full);
        let board = BoardHint::from_deck(&deck);
        let snap = derive_snapshot(&model, "Claude", &state, board, &|_| 0, Instant::now());
        assert!(snap.visible);
        assert!(snap.full_board);
        assert!(!snap.can_expand);
        assert!(!snap.can_dismiss);
        assert!(
            snap.actions
                .iter()
                .any(|a| a.kind == ProgressActionKind::ReturnToChat)
        );
    }

    #[test]
    fn responsive_layout_breakpoints_and_step_updates_work() {
        use crate::model::progress::{ProgressOverride, StripLayout};
        assert_eq!(StripLayout::for_width(720.), StripLayout::Wide);
        assert_eq!(StripLayout::for_width(540.), StripLayout::Medium);
        assert_eq!(StripLayout::for_width(400.), StripLayout::Compact);

        let model = session();
        let mut state = ProgressState::default();
        let now = Instant::now();
        state.set_override(
            ProgressOverride {
                kind: Some(StripKind::Busy),
                title: Some("Flux 0.11.0".into()),
                steps: Some(vec![
                    ProgressStep {
                        name: "Mac probe".into(),
                        state: StepState::Run,
                        note: None,
                        agent: Some("claude".into()),
                        target: Some("version#probe-mac".into()),
                    },
                    ProgressStep {
                        name: "Windows probe".into(),
                        state: StepState::Next,
                        note: None,
                        agent: Some("chatgpt".into()),
                        target: Some("version#probe-win".into()),
                    },
                ]),
                ..Default::default()
            },
            true,
            now,
        );
        state.update_step(
            "Mac probe",
            Some(StepState::Done),
            Some(Some("4 of 4".into())),
            now,
        );
        state.update_step(
            "Windows probe",
            Some(StepState::Run),
            Some(Some("building".into())),
            now,
        );
        let snap = derive_snapshot(&model, "Claude", &state, BoardHint::none(), &|_| 0, now);
        assert_eq!(snap.steps[0].state, StepState::Done);
        assert_eq!(snap.steps[0].note.as_deref(), Some("4 of 4"));
        assert_eq!(snap.steps[1].state, StepState::Run);
        assert_eq!(snap.text, "building");
        assert_eq!(snap.side.as_deref(), Some("1/2"));
    }

    #[test]
    fn failed_turn_renders_bad_strip_kind() {
        let mut model = session();
        model.entries.push(Entry {
            id: 1,
            kind: EntryKind::TurnEnd(TurnSummary {
                duration: Duration::from_secs(2),
                cost_usd: 0.,
                is_error: true,
                reason: Some("API error".into()),
                errors: Vec::new(),
                new_lsp_errors: None,
            }),
        });
        let state = ProgressState::default();
        let snap = derive_snapshot(
            &model,
            "Claude",
            &state,
            BoardHint::none(),
            &|_| 0,
            Instant::now(),
        );
        assert!(snap.visible);
        assert_eq!(snap.kind, StripKind::Bad);
    }
}
