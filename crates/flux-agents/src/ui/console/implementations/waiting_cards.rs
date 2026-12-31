use std::time::Instant;

use flux_agent::{Answer, PendingKind};
use gpui::prelude::*;
use gpui::{
    Animation, AnimationExt, AnyElement, App, ClickEvent, Context, Div, Entity, EntityId,
    HighlightStyle, SharedString, Stateful, StyledText, Window, div, px,
};

use crate::api::{AgentConsoleEvent, ApprovalFact};
use crate::model::cards::{
    beginning, fact_label, grant_words, is_run_card, run_details, run_stops, visible,
};
use crate::model::console::{
    Picks, Press, QuickQuestion, option_label, permission_subject, quick_question,
};
use crate::session::AgentSession;
use crate::ui::blocks::{AnswerLook, answer_button, answer_row, answer_strip, code_line};
use crate::ui::console::implementations::agent_console::{LIST_INSET, ROW_PADDING};
use crate::ui::console::implementations::quick_permission::{
    COMMAND_LINES, COMMAND_PADDING, FACT_LINES, STOPS_GAP, STOPS_LINES, STOPS_SIGN,
};
use crate::ui::console::implementations::session_rows::{ROW_GAP, SIGN_ROOM};
use crate::ui::console::{AgentConsole, NextQuestion, QuickAnswer, QuickPermission, Waiting};
use flux_base::components::{self as ui, RADIUS_SM};
use flux_base::i18n::{tr, trf, trn};
use flux_base::icons::{IconName, icon};
use flux_base::motion;
use flux_base::theme::{self, UiColors};

/// The height a waiting card slides open to at most (`motion::SMOOTH`).
const OPEN_HEIGHT: f32 = 600.;

/// A console narrower than this has the short names of the answers to a run.
const SHORT_ANSWERS: f32 = 240.;

/// What a row's words keep from its edges: the agent's sign with its gap.
const WORDS_INSET: f32 = SIGN_ROOM + ROW_GAP;

/// A line of the tooltip with a long command, and the most letters in it.
const TIP_LINE: f32 = 19.;
const TIP_LETTERS: usize = 100;

/// How many options a question offers in the console (digits 1–9).
pub(in crate::ui::console) const MAX_OPTIONS: usize = 9;

impl AgentConsole {
    /// A question's option `index` for the session, on the card's current step: one answer —
    /// taken and the next question (the last one sends); several answers — toggled. The one past
    /// the options opens the chat ("Other", a long answer).
    pub(in crate::ui::console) fn answer(
        &mut self,
        session: &Entity<AgentSession>,
        request: &str,
        index: usize,
        press: Press,
        cx: &mut Context<Self>,
    ) {
        let Some(quick) = self.quick_question(session, cx) else {
            return;
        };
        if !self.takes_answer(session, request, press, cx) {
            return;
        }
        let Some(question) = quick.questions.get(quick.step) else {
            return;
        };
        let shown = question.options.len().min(MAX_OPTIONS - 1);
        if index == shown {
            open_question(session, request, true, cx);
            return;
        }
        if index > shown {
            return;
        }
        let picks = self
            .picks
            .entry(quick.request.clone())
            .or_insert_with(|| Picks::new(quick.questions.len()));
        let chosen = &mut picks.chosen[quick.step];
        if question.multi_select {
            match chosen.iter().position(|option| *option == index) {
                Some(position) => {
                    chosen.remove(position);
                }
                None => chosen.push(index),
            }
            cx.notify();
            return;
        }
        *chosen = vec![index];
        self.go_on(session, cx);
    }

    /// Whether an answer to `request` pressed now counts: it is what the row shows, long enough to
    /// be read, and what the session waits for.
    fn takes_answer(
        &self,
        session: &Entity<AgentSession>,
        request: &str,
        press: Press,
        cx: &App,
    ) -> bool {
        let waits = session.read(cx).model().pending.first();
        let waits = waits.map(|pending| pending.id.as_str());
        let (id, now) = (session.entity_id(), Instant::now());
        self.live.guard.answers(id, request, waits, press, now)
    }

    /// Next (Send on the last question): once the current step has an answer.
    pub(in crate::ui::console) fn next_question(
        &mut self,
        session: &Entity<AgentSession>,
        press: Press,
        cx: &mut Context<Self>,
    ) {
        let quick = self.quick_question(session, cx);
        if quick.is_some_and(|quick| self.takes_answer(session, &quick.request, press, cx)) {
            self.go_on(session, cx);
        }
    }

    fn go_on(&mut self, session: &Entity<AgentSession>, cx: &mut Context<Self>) {
        let Some(quick) = self.quick_question(session, cx) else {
            return;
        };
        let Some(picks) = self.picks.get_mut(&quick.request) else {
            return;
        };
        if picks.chosen.get(quick.step).is_none_or(Vec::is_empty) {
            return;
        }
        if quick.step + 1 < quick.questions.len() {
            picks.step = quick.step + 1;
            cx.notify();
            return;
        }
        let answers = crate::cards::question_answers(&quick.questions, &picks.chosen, &[]);
        // The card leaves as it was answered: the last pick checked.
        if let Some((_, Waiting::Question(shown))) = self.waiting.get_mut(&session.entity_id()) {
            shown.step = quick.step;
            shown.chosen = picks.chosen[quick.step].clone();
        }
        self.picks.remove(&quick.request);
        let request = quick.request;
        session.update(cx, |session, cx| {
            session.answer(&request, Answer::Answers(answers), cx)
        });
    }

    pub(in crate::ui::console) fn quick_question(
        &self,
        session: &Entity<AgentSession>,
        cx: &App,
    ) -> Option<QuickQuestion> {
        let pending = session.read(cx).model().pending.first()?;
        quick_question(pending, &self.picks)
    }

    /// The session's waiting tool/edit permission request for inline answering in the console.
    pub(in crate::ui::console) fn quick_permission(
        &self,
        session: &Entity<AgentSession>,
        cx: &App,
    ) -> Option<QuickPermission> {
        let pending = session.read(cx).model().pending.first()?;
        match &pending.kind {
            PendingKind::Tool | PendingKind::Edit(_) => {}
            PendingKind::Questions(_) | PendingKind::Plan { .. } => return None,
        }
        // The whole command: what is allowed is seen before it is.
        let detail = pending
            .input
            .get("command")
            .and_then(|command| command.as_str())
            .map(|command| command.trim().to_string())
            .unwrap_or_else(|| permission_subject(pending));
        let runs = is_run_card(pending);
        let approval = session.read(cx).approval(&pending.id);
        let grant = approval.and_then(|approval| approval.grant.as_ref());
        let always_option_id = pending
            .permission_options
            .iter()
            .find(|o| o.kind == flux_agent::PermissionOptionKind::AllowAlways)
            .map(|o| (tr(&o.name).to_string(), o.option_id.clone()));
        let always_label = if pending.suppress_always_allow {
            None
        } else if let Some((name, _)) = &always_option_id {
            Some(name.clone())
        } else if runs && !pending.suggestions.is_empty() {
            Some(tr("Allow in This Session").to_string())
        } else if !pending.suggestions.is_empty() {
            Some(trf("Always for {0}", &[&pending.display_name]))
        } else {
            None
        };
        let details = approval.map(run_details).unwrap_or_default();
        Some(QuickPermission {
            request: pending.id.clone(),
            detail: visible(&detail),
            always_label,
            always_about: grant.map(|grant| visible(&grant_words(&grant.scope))),
            runs,
            facts: console_facts(details),
            stops: approval.and_then(run_stops),
            whole: false,
            always_option_id: always_option_id.map(|(_, id)| id),
            allow_suggestions: pending.suggestions.clone(),
        })
    }

    /// How many number keys the card drawn under a session's row takes, from 1 on.
    pub(in crate::ui::console) fn card_keys(&self, id: EntityId) -> usize {
        match self.waiting.get(&id) {
            Some((_, Waiting::Permission(permission))) => permission.answers().len(),
            // The one past the options opens the chat.
            Some((_, Waiting::Question(quick))) => {
                quick.current().options.len().min(MAX_OPTIONS - 1) + 1
            }
            Some((_, Waiting::Plan(_))) | None => 0,
        }
    }

    /// Presses the button `index` of the permission `request` as it was drawn.
    pub(in crate::ui::console) fn answer_permission(
        &mut self,
        session: &Entity<AgentSession>,
        request: &str,
        index: usize,
        press: Press,
        cx: &mut Context<Self>,
    ) {
        let drawn = self.waiting.get(&session.entity_id());
        let Some((_, Waiting::Permission(drawn))) = drawn.filter(|(id, _)| id == request) else {
            return;
        };
        let Some(answer) = drawn.answers().get(index).copied() else {
            return;
        };
        if !self.takes_answer(session, request, press, cx) {
            return;
        }
        match drawn.word(answer) {
            Some(word) => session.update(cx, |session, cx| session.answer(request, word, cx)),
            None => open_question(session, request, false, cx),
        }
    }

    /// A plan's approval from the console (the plain one: edits are still asked about).
    fn approve_plan(
        &mut self,
        session: &Entity<AgentSession>,
        request: &str,
        cx: &mut Context<Self>,
    ) {
        if self.takes_answer(session, request, Press::Click, cx) {
            let answer = Answer::ApprovePlan {
                accept_edits: false,
            };
            session.update(cx, |session, cx| session.answer(request, answer, cx));
        }
    }

    /// What a live session shows under its lines while it waits: the answers to a permission, a
    /// plan or a question; just answered — the same card collapsing, taking no input.
    pub(in crate::ui::console) fn render_waiting(
        &mut self,
        index: usize,
        session: &Entity<AgentSession>,
        indent: f32,
        window: &Window,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let id = session.entity_id();
        let width = self.live.width.get() - 2. * (LIST_INSET + ROW_PADDING) - WORDS_INSET - indent;
        let mut current = self.waiting_card(session, cx);
        if let Some((_, Waiting::Permission(permission))) = &mut current {
            permission.measure(width, window);
        }
        self.note_waiting(id, current.clone());
        if let Some((request, card)) = current {
            let content = div()
                .overflow_hidden()
                .child(self.render_card(index, session, &card, window, ui, cx));
            if !motion::enabled() {
                return Some(content.into_any_element());
            }
            // It slides open when the session starts to wait: once per question (the animation's
            // id), then it stays still — no frames asked for after.
            let curve = motion::SMOOTH;
            return Some(
                content
                    .with_animation(
                        SharedString::from(format!("claude-console-open-{index}-{request}")),
                        Animation::new(curve.duration()).with_easing(move |t| curve.ease(t)),
                        |content, delta| {
                            content
                                .max_h(px(OPEN_HEIGHT * delta))
                                .opacity(delta.min(1.))
                        },
                    )
                    .into_any_element(),
            );
        }
        let (progress, card) = self
            .answered
            .get(&id)
            .map(|leaving| (leaving.progress(window), leaving.value.clone()))?;
        let card = self.render_card(index, session, &card, window, ui, cx);
        Some(
            motion::inert(motion::leaving_style(
                div()
                    .id(("claude-console-answered", index))
                    .overflow_hidden()
                    .max_h(px(OPEN_HEIGHT * (1. - progress)))
                    .child(card),
                progress,
                (0.5, 0.),
            ))
            .into_any_element(),
        )
    }

    /// The first request of a session and the card that answers it.
    fn waiting_card(&self, session: &Entity<AgentSession>, cx: &App) -> Option<(String, Waiting)> {
        let pending = session.read(cx).model().pending.first()?;
        let request = pending.id.clone();
        if let Some(quick) = self.quick_question(session, cx) {
            return Some((request, Waiting::Question(quick)));
        }
        if let Some(permission) = self.quick_permission(session, cx) {
            return Some((request, Waiting::Permission(permission)));
        }
        matches!(pending.kind, PendingKind::Plan { .. })
            .then(|| (request.clone(), Waiting::Plan(request)))
    }

    fn render_card(
        &self,
        index: usize,
        session: &Entity<AgentSession>,
        card: &Waiting,
        window: &Window,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        match card {
            Waiting::Question(quick) => self.render_question(index, session, quick, ui, cx),
            Waiting::Permission(permission) => {
                self.render_permission(index, session, permission, window, ui, cx)
            }
            Waiting::Plan(request) => self.render_plan(index, session, request, ui, cx),
        }
    }

    /// What is asked for, whole, and the answers: 1, 2, 3 on the selected row. A run that doesn't
    /// fit whole is only opened or declined here.
    fn render_permission(
        &self,
        row: usize,
        session: &Entity<AgentSession>,
        permission: &QuickPermission,
        window: &Window,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let buttons = permission.answers().into_iter().enumerate();
        let buttons = buttons.map(|(index, answer)| {
            let (label, look) = self.answer_look(permission, answer);
            let about = permission.always_about.as_deref();
            let about = match answer {
                QuickAnswer::Always => about,
                QuickAnswer::OpenChat => Some(tr(
                    "Not everything that will run fits here: it is allowed in the chat",
                )),
                QuickAnswer::Allow | QuickAnswer::Deny => None,
            };
            let (session, request) = (session.clone(), permission.request.clone());
            console_answer("perm", row, index, label, look, about, ui).on_click(cx.listener(
                move |this, _: &ClickEvent, _, cx| {
                    cx.stop_propagation();
                    this.answer_permission(&session, &request, index, Press::Click, cx)
                },
            ))
        });
        let buttons: Vec<_> = buttons.collect();
        let command = code_line(permission.detail.clone(), ui)
            .id(("claude-console-command", row))
            .px(px(COMMAND_PADDING))
            .line_clamp(COMMAND_LINES)
            .text_ellipsis()
            .when(permission.runs && !permission.whole, |command| {
                command.tooltip(ui::tooltip(command_tip(&permission.detail, window), None))
            });
        let facts = permission.facts.iter().map(|(name, text, most)| {
            let line = QuickPermission::fact_line(name, text);
            let quiet = HighlightStyle {
                color: Some(ui.text_muted),
                ..Default::default()
            };
            let line = StyledText::new(line).with_highlights([(0..name.len() + 1, quiet)]);
            words(ui).line_clamp(*most).text_ellipsis().child(line)
        });
        let facts: Vec<_> = facts.collect();
        let stops = permission.stops.clone().map(|stops| {
            div()
                .w_full()
                .min_w_0()
                .flex()
                .items_start()
                .gap(px(STOPS_GAP))
                .child(
                    icon(IconName::Warning, ui.warning)
                        .size(px(STOPS_SIGN))
                        .mt(px(3.)),
                )
                .child(
                    words(ui)
                        .flex_1()
                        .line_clamp(STOPS_LINES)
                        .text_ellipsis()
                        .child(stops),
                )
        });
        card()
            .child(command)
            .when(!facts.is_empty(), |card| {
                card.child(div().flex().flex_col().gap(px(2.)).children(facts))
            })
            .children(stops)
            .child(answers(buttons))
            .into_any_element()
    }

    fn answer_look(
        &self,
        permission: &QuickPermission,
        answer: QuickAnswer,
    ) -> (String, AnswerLook) {
        let short = permission.runs && self.live.width.get() < SHORT_ANSWERS;
        match answer {
            QuickAnswer::Allow if permission.runs => {
                (tr("Allow Once").to_string(), AnswerLook::Recommended)
            }
            QuickAnswer::Allow => (tr("Allow").to_string(), AnswerLook::Recommended),
            QuickAnswer::Always if short => (tr("Allow in Session").to_string(), AnswerLook::Plain),
            QuickAnswer::Always => {
                let always = permission.always_label.clone();
                (always.unwrap_or_default(), AnswerLook::Plain)
            }
            QuickAnswer::OpenChat => (tr("Open chat").to_string(), AnswerLook::Recommended),
            QuickAnswer::Deny => (tr("Deny").to_string(), AnswerLook::Plain),
        }
    }

    /// A waiting plan: Approve, Open the Plan.
    fn render_plan(
        &self,
        row: usize,
        session: &Entity<AgentSession>,
        request: &str,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (approve, open) = (session.clone(), session.clone());
        let request = request.to_string();
        let plan = request.clone();
        let button = |id: &'static str, label: &'static str, look| {
            compact_answer(answer_button((id, row), label, look, ui))
        };
        card()
            .child(answers([
                button(
                    "claude-console-approve",
                    tr("Approve"),
                    AnswerLook::Recommended,
                )
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    cx.stop_propagation();
                    this.approve_plan(&approve, &request, cx)
                })),
                button(
                    "claude-console-plan",
                    tr("Open the Plan"),
                    AnswerLook::Plain,
                )
                .on_click(cx.listener(move |_, _: &ClickEvent, _, cx| {
                    cx.stop_propagation();
                    open_question(&open, &plan, true, cx)
                })),
            ]))
            .into_any_element()
    }

    /// The options of a question (the card's current step); the last one opens the chat. Several
    /// answers toggle on a strip and go on with Next / Send.
    fn render_question(
        &self,
        row: usize,
        session: &Entity<AgentSession>,
        quick: &QuickQuestion,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let question = quick.current();
        let options = &question.options[..question.options.len().min(MAX_OPTIONS - 1)];
        let in_chat = {
            let (session, index) = (session.clone(), options.len());
            let request = quick.request.clone();
            console_answer(
                "option",
                row,
                index,
                tr("Answer in the Chat…").to_string(),
                AnswerLook::Quiet,
                None,
                ui,
            )
            // Without a box of its own, its words stand in line with the answers above.
            .ml(px(-10.))
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                cx.stop_propagation();
                this.answer(&session, &request, index, Press::Click, cx)
            }))
        };
        if !question.multi_select {
            let buttons = options.iter().enumerate().map(|(index, option)| {
                let (session, request) = (session.clone(), quick.request.clone());
                let (label, recommended) = option_label(&option.label);
                let look = match recommended {
                    true => AnswerLook::Recommended,
                    false => AnswerLook::Plain,
                };
                let about = Some(option.description.as_str());
                console_answer("option", row, index, label.to_string(), look, about, ui).on_click(
                    cx.listener(move |this, _: &ClickEvent, _, cx| {
                        cx.stop_propagation();
                        this.answer(&session, &request, index, Press::Click, cx)
                    }),
                )
            });
            let buttons: Vec<_> = buttons.chain([in_chat]).collect();
            return card().child(answers(buttons)).into_any_element();
        }
        let strip = options.iter().enumerate().map(|(index, option)| {
            let (label, recommended) = option_label(&option.label);
            let id = SharedString::from(format!("claude-console-option-{row}-{index}"));
            (
                id.into(),
                label.to_string().into(),
                quick.chosen.contains(&index),
                recommended,
            )
        });
        let last = quick.step + 1 == quick.questions.len();
        let picked = !quick.chosen.is_empty();
        let next = {
            let session = session.clone();
            compact_answer(answer_button(
                SharedString::from(format!("claude-console-next-{row}-{}", quick.step)),
                if last { tr("Send") } else { tr("Next") },
                AnswerLook::Recommended,
                ui,
            ))
            .when(!picked, |button| button.opacity(0.5).cursor_default())
            .tooltip(ui::tooltip(
                if last { tr("Send") } else { tr("Next") },
                ui::shortcut_for(&NextQuestion, cx),
            ))
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                cx.stop_propagation();
                this.next_question(&session, Press::Click, cx)
            }))
        };
        card()
            .child(
                answer_strip(strip, ui, |index, option| {
                    let (session, request) = (session.clone(), quick.request.clone());
                    option
                        .min_h(px(27.))
                        .px(px(9.))
                        .py(px(3.))
                        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                            cx.stop_propagation();
                            this.answer(&session, &request, index, Press::Click, cx)
                        }))
                })
                .text_size(px(theme::TEXT_SM)),
            )
            .child(answers([next, in_chat]))
            .into_any_element()
    }
}

/// The chat with this very question open: it may not be the one the chat would open itself.
fn open_question(
    session: &Entity<AgentSession>,
    request: &str,
    write: bool,
    cx: &mut Context<AgentConsole>,
) {
    cx.emit(AgentConsoleEvent::OpenQuestion {
        session: session.clone(),
        request: request.to_string(),
        write,
    });
}

/// The facts with the most lines each takes: another command has as much place as the first.
fn console_facts(details: Vec<(ApprovalFact, String)>) -> Vec<(&'static str, String, usize)> {
    let details = details.into_iter().map(|(fact, text)| {
        let lines = match fact {
            ApprovalFact::Before => COMMAND_LINES,
            _ => FACT_LINES,
        };
        (fact_label(fact), text, lines)
    });
    details.collect()
}

/// The beginning of a long command, no taller than a half of the window.
fn command_tip(command: &str, window: &Window) -> String {
    let height = f32::from(window.viewport_size().height);
    let lines = (height * 0.5 / TIP_LINE).max(4.) as usize;
    let (shown, more) = beginning(command, lines, TIP_LETTERS);
    match more {
        0 => shown,
        more => format!("{shown}\n{}", trn(more, "{n} more line", "{n} more lines")),
    }
}

fn words(ui: UiColors) -> Div {
    div()
        .min_w_0()
        .w_full()
        .text_size(px(theme::TEXT_SM))
        .text_color(ui.foreground)
}

fn card() -> Div {
    div().flex().flex_col().gap(px(7.))
}

fn answers(buttons: impl IntoIterator<Item = Stateful<Div>>) -> Div {
    answer_row().gap(px(6.)).children(buttons)
}

/// An answer button as small as a row of the console.
pub(in crate::ui::console) fn compact_answer(button: Stateful<Div>) -> Stateful<Div> {
    button
        .min_h(px(27.))
        .px(px(10.))
        .py(px(3.))
        .rounded(px(RADIUS_SM))
        .text_size(px(theme::TEXT_SM))
}

/// Answer `index` of the row's card; its tooltip says its digit and, of an option, what it means.
fn console_answer(
    kind: &str,
    row: usize,
    index: usize,
    label: String,
    look: AnswerLook,
    about: Option<&str>,
    ui: UiColors,
) -> Stateful<Div> {
    let about = about
        .filter(|about| !about.is_empty())
        .unwrap_or(&label)
        .to_string();
    let id = SharedString::from(format!("claude-console-{kind}-{row}-{index}"));
    compact_answer(answer_button(id, label, look, ui))
        .tooltip(ui::tooltip(about, Some((index + 1).to_string().into())))
}
