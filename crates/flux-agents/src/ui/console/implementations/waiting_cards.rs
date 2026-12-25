use flux_agent::{Answer, PendingKind};
use gpui::prelude::*;
use gpui::{
    Animation, AnimationExt, AnyElement, App, ClickEvent, Context, Div, Entity, SharedString,
    Stateful, Window, div, px,
};

use crate::api::{AgentConsoleEvent, SessionRef};
use crate::model::console::{
    Picks, QuickQuestion, option_label, permission_subject, quick_question,
};
use crate::session::AgentSession;
use crate::ui::blocks::{AnswerLook, answer_button, answer_row, answer_strip, code_line};
use crate::ui::console::{AgentConsole, NextQuestion, QuickPermission, Waiting};
use flux_base::components::{self as ui, RADIUS_SM};
use flux_base::i18n::{tr, trf};
use flux_base::motion;
use flux_base::theme::{self, UiColors};

/// The height a waiting card slides open to at most (`motion::SMOOTH`).
const OPEN_HEIGHT: f32 = 600.;

/// How many options a question offers in the console (digits 1–9).
pub(in crate::ui::console) const MAX_OPTIONS: usize = 9;

impl AgentConsole {
    /// A question's option `index` for the session, on the card's current step: one answer —
    /// taken and the next question (the last one sends); several answers — toggled. The one past
    /// the options opens the chat ("Other", a long answer).
    pub(in crate::ui::console) fn answer(
        &mut self,
        session: &Entity<AgentSession>,
        index: usize,
        cx: &mut Context<Self>,
    ) {
        let Some(quick) = self.quick_question(session, cx) else {
            return;
        };
        let Some(question) = quick.questions.get(quick.step) else {
            return;
        };
        let shown = question.options.len().min(MAX_OPTIONS - 1);
        if index == shown {
            cx.emit(AgentConsoleEvent::Open(SessionRef::Live(session.clone())));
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
        self.next_question(session, cx);
    }

    /// Next (Send on the last question): once the current step has an answer.
    pub(in crate::ui::console) fn next_question(
        &mut self,
        session: &Entity<AgentSession>,
        cx: &mut Context<Self>,
    ) {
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
        let always_option_id = pending
            .permission_options
            .iter()
            .find(|o| o.kind == flux_agent::PermissionOptionKind::AllowAlways)
            .map(|o| (tr(&o.name).to_string(), o.option_id.clone()));
        let always_label = if pending.suppress_always_allow {
            None
        } else if let Some((name, _)) = &always_option_id {
            Some(name.clone())
        } else if !pending.suggestions.is_empty() {
            Some(trf("Always for {0}", &[&pending.display_name]))
        } else {
            None
        };
        Some(QuickPermission {
            request: pending.id.clone(),
            detail,
            always_label,
            always_option_id: always_option_id.map(|(_, id)| id),
            allow_suggestions: pending.suggestions.clone(),
        })
    }

    /// Answers an inline permission card from the console (0 = Allow, 1 = Always if present else
    /// Deny, 2 = Deny when Always is present).
    pub(in crate::ui::console) fn answer_permission(
        &mut self,
        session: &Entity<AgentSession>,
        index: usize,
        cx: &mut Context<Self>,
    ) {
        let Some(perm) = self.quick_permission(session, cx) else {
            return;
        };
        let has_always = perm.always_label.is_some();
        let answer = match (index, has_always) {
            (0, _) => Answer::Allow {
                remember: Vec::new(),
            },
            (1, true) => {
                if let Some(option_id) = perm.always_option_id {
                    Answer::ChooseOption { option_id }
                } else {
                    Answer::Allow {
                        remember: perm.allow_suggestions,
                    }
                }
            }
            (1, false) | (2, true) => Answer::Deny {
                message: String::new(),
                interrupt: false,
            },
            _ => return,
        };
        let request = perm.request;
        session.update(cx, |session, cx| session.answer(&request, answer, cx));
    }

    /// A plan's approval from the console (the plain one: edits are still asked about).
    pub(in crate::ui::console) fn approve_plan(
        &mut self,
        session: &Entity<AgentSession>,
        cx: &mut Context<Self>,
    ) {
        let request = session
            .read(cx)
            .model()
            .pending
            .first()
            .and_then(|pending| {
                matches!(pending.kind, PendingKind::Plan { .. }).then(|| pending.id.clone())
            });
        if let Some(request) = request {
            let answer = Answer::ApprovePlan {
                accept_edits: false,
            };
            session.update(cx, |session, cx| session.answer(&request, answer, cx));
        }
    }

    /// What a live session shows under its lines while it waits: the answers to a permission, a
    /// plan or a question; just answered — the same card collapsing, taking no input.
    pub(in crate::ui::console) fn render_waiting(
        &mut self,
        index: usize,
        session: &Entity<AgentSession>,
        window: &Window,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let id = session.entity_id();
        let current = self.waiting_card(session, cx);
        self.note_waiting(id, current.clone());
        if let Some((request, card)) = current {
            let content = div()
                .overflow_hidden()
                .child(self.render_card(index, session, &card, ui, cx));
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
        let card = self.render_card(index, session, &card, ui, cx);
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
        matches!(pending.kind, PendingKind::Plan { .. }).then_some((request, Waiting::Plan))
    }

    fn render_card(
        &self,
        index: usize,
        session: &Entity<AgentSession>,
        card: &Waiting,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        match card {
            Waiting::Question(quick) => self.render_question(index, session, quick, ui, cx),
            Waiting::Permission(permission) => {
                self.render_permission(index, session, permission, ui, cx)
            }
            Waiting::Plan => self.render_plan(index, session, ui, cx),
        }
    }

    /// What is asked for, whole, and the answers: 1, 2, 3 on the selected row.
    fn render_permission(
        &self,
        row: usize,
        session: &Entity<AgentSession>,
        permission: &QuickPermission,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let mut choices = vec![(tr("Allow").to_string(), AnswerLook::Recommended)];
        if let Some(always) = &permission.always_label {
            choices.push((always.clone(), AnswerLook::Plain));
        }
        choices.push((tr("Deny").to_string(), AnswerLook::Plain));
        let buttons = choices
            .into_iter()
            .enumerate()
            .map(|(index, (label, look))| {
                let session = session.clone();
                console_answer("perm", row, index, label, look, None, ui).on_click(cx.listener(
                    move |this, _: &ClickEvent, _, cx| {
                        cx.stop_propagation();
                        this.answer_permission(&session, index, cx)
                    },
                ))
            });
        card()
            .child(
                code_line(permission.detail.clone(), ui)
                    .px(px(8.))
                    .line_clamp(4),
            )
            .child(answers(buttons.collect::<Vec<_>>()))
            .into_any_element()
    }

    /// A waiting plan: Approve, Open the Plan.
    fn render_plan(
        &self,
        row: usize,
        session: &Entity<AgentSession>,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (approve, open) = (session.clone(), session.clone());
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
                    this.approve_plan(&approve, cx)
                })),
                button(
                    "claude-console-plan",
                    tr("Open the Plan"),
                    AnswerLook::Plain,
                )
                .on_click(cx.listener(move |_, _: &ClickEvent, _, cx| {
                    cx.stop_propagation();
                    cx.emit(AgentConsoleEvent::Open(SessionRef::Live(open.clone())))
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
                this.answer(&session, index, cx)
            }))
        };
        if !question.multi_select {
            let buttons = options.iter().enumerate().map(|(index, option)| {
                let session = session.clone();
                let (label, recommended) = option_label(&option.label);
                let look = match recommended {
                    true => AnswerLook::Recommended,
                    false => AnswerLook::Plain,
                };
                let about = Some(option.description.as_str());
                console_answer("option", row, index, label.to_string(), look, about, ui).on_click(
                    cx.listener(move |this, _: &ClickEvent, _, cx| {
                        cx.stop_propagation();
                        this.answer(&session, index, cx)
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
                this.next_question(&session, cx)
            }))
        };
        card()
            .child(
                answer_strip(strip, ui, |index, option| {
                    let session = session.clone();
                    option
                        .min_h(px(27.))
                        .px(px(9.))
                        .py(px(3.))
                        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                            cx.stop_propagation();
                            this.answer(&session, index, cx)
                        }))
                })
                .text_size(px(theme::TEXT_SM)),
            )
            .child(answers([next, in_chat]))
            .into_any_element()
    }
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
