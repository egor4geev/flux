use flux_agent::{Answer, PendingKind};
use gpui::prelude::*;
use gpui::{AnyElement, App, ClickEvent, Context, Entity, SharedString, div, px};

use crate::api::{AgentConsoleEvent, SessionRef};
use crate::model::console::{Picks, QuickQuestion, quick_question};
use crate::session::AgentSession;
use crate::ui::console::{AgentConsole, MAX_OPTIONS, QuickPermission, Waiting};
use flux_base::components::{self as ui, RADIUS_SM};
use flux_base::i18n::{tr, trf};
use flux_base::icons::{IconName, icon};
use flux_base::theme::{self, UiColors};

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
        let detail = pending
            .input
            .get("command")
            .and_then(|v| v.as_str())
            .map(crate::transcript::first_line)
            .or_else(|| {
                pending
                    .input
                    .get("file_path")
                    .or_else(|| pending.input.get("path"))
                    .and_then(|v| v.as_str())
                    .map(str::to_string)
            })
            .or_else(|| pending.description.clone())
            .unwrap_or_else(|| pending.display_name.clone());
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

    /// Inline permission card right inside a waiting session row: command/target snippet + 1/2/3.
    pub(in crate::ui::console) fn render_permission(
        &self,
        row_index: usize,
        session: &Entity<AgentSession>,
        perm: &QuickPermission,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let mut choices: Vec<String> = vec![tr("Allow").to_string()];
        if let Some(always) = &perm.always_label {
            choices.push(always.clone());
        }
        choices.push(tr("Deny").to_string());
        let option = |index: usize, label: String, primary: bool| {
            let session = session.clone();
            div()
                .id(SharedString::from(format!(
                    "claude-console-perm-{row_index}-{index}"
                )))
                .px(px(8.))
                .py(px(5.))
                .rounded(px(RADIUS_SM))
                .bg(if primary {
                    ui.accent_soft
                } else {
                    UiColors::tint(ui.foreground, 0.04)
                })
                .hover(move |style| style.bg(ui.hover))
                .flex()
                .items_center()
                .gap_2()
                .text_size(px(theme::TEXT_SM))
                .text_color(if primary {
                    ui.foreground
                } else {
                    ui.text_muted
                })
                .child(
                    div()
                        .flex_none()
                        .size(px(16.))
                        .rounded(px(4.))
                        .border_1()
                        .border_color(ui.island_border)
                        .flex()
                        .items_center()
                        .justify_center()
                        .font_family(theme::code_font())
                        .text_size(px(theme::TEXT_XS))
                        .text_color(ui.dim)
                        .child((index + 1).to_string()),
                )
                .child(div().flex_1().min_w_0().truncate().child(label))
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    cx.stop_propagation();
                    this.answer_permission(&session, index, cx)
                }))
        };
        div()
            .mt_1p5()
            .p(px(8.))
            .rounded(px(RADIUS_SM))
            .bg(ui.input_background)
            .border_1()
            .border_color(ui.island_border)
            .flex()
            .flex_col()
            .gap(px(5.))
            .child(
                div()
                    .px(px(6.))
                    .py(px(4.))
                    .rounded(px(4.))
                    .bg(UiColors::tint(ui.foreground, 0.05))
                    .font_family(theme::code_font())
                    .text_size(px(theme::TEXT_XS))
                    .text_color(ui.foreground)
                    .truncate()
                    .child(perm.detail.clone()),
            )
            .children(
                choices
                    .into_iter()
                    .enumerate()
                    .map(|(index, label)| option(index, label, index == 0)),
            )
    }

    /// A waiting plan's approval under its session: Approve, Open the Plan.
    pub(in crate::ui::console) fn render_plan(
        &self,
        index: usize,
        session: &Entity<AgentSession>,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let approve = session.clone();
        let open = session.clone();
        div()
            .mt_2()
            .flex()
            .gap_2()
            .child(
                ui::primary_button(("claude-console-approve", index), tr("Approve"), true, ui)
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        cx.stop_propagation();
                        this.approve_plan(&approve, cx)
                    })),
            )
            .child(
                ui::text_button(
                    ("claude-console-plan", index),
                    tr("Open the Plan"),
                    false,
                    ui,
                )
                .on_click(cx.listener(move |_, _: &ClickEvent, _, cx| {
                    cx.stop_propagation();
                    cx.emit(AgentConsoleEvent::Open(SessionRef::Live(open.clone())))
                })),
            )
            .into_any_element()
    }

    /// A waiting question's options under its session (the card's current step); the last one
    /// opens the chat. Several answers toggle with a check and go on with Next / Send.
    pub(in crate::ui::console) fn render_options(
        &self,
        row_index: usize,
        session: &Entity<AgentSession>,
        quick: &QuickQuestion,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let question = quick.current();
        let multi = question.multi_select;
        let option = |index: usize, label: SharedString, picked: Option<bool>| {
            let session = session.clone();
            let muted = picked.is_none();
            let mark = match picked {
                Some(true) => icon(IconName::Check, ui.accent_text)
                    .size(px(12.))
                    .into_any_element(),
                _ => div()
                    .font_family(theme::code_font())
                    .text_size(px(theme::TEXT_XS))
                    .text_color(ui.dim)
                    .child((index + 1).to_string())
                    .into_any_element(),
            };
            div()
                .id(SharedString::from(format!(
                    "claude-console-option-{row_index}-{index}"
                )))
                .px(px(10.))
                .py(px(6.))
                .rounded(px(RADIUS_SM))
                .bg(if picked == Some(true) {
                    ui.accent_soft
                } else {
                    UiColors::tint(ui.foreground, 0.04)
                })
                .hover(move |style| style.bg(ui.hover))
                .flex()
                .gap(px(10.))
                .text_size(px(theme::TEXT_SM + 0.5))
                .text_color(if muted { ui.text_muted } else { ui.foreground })
                .child(
                    div()
                        .flex_none()
                        .w(px(12.))
                        .h(px(18.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(mark),
                )
                .child(div().flex_1().min_w_0().child(label))
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    cx.stop_propagation();
                    this.answer(&session, index, cx)
                }))
        };
        let shown: Vec<SharedString> = question
            .options
            .iter()
            .take(MAX_OPTIONS - 1)
            .map(|option| option.label.clone().into())
            .collect();
        let count = shown.len();
        let last = quick.step + 1 == quick.questions.len();
        let next = multi.then(|| {
            let session = session.clone();
            div().flex().justify_end().child(
                ui::primary_button(
                    SharedString::from(format!("claude-console-next-{row_index}-{}", quick.step)),
                    if last { tr("Send") } else { tr("Next") },
                    !quick.chosen.is_empty(),
                    ui,
                )
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    cx.stop_propagation();
                    this.next_question(&session, cx)
                })),
            )
        });
        div()
            .mt_2()
            .flex()
            .flex_col()
            .gap(px(5.))
            .children(
                shown.into_iter().enumerate().map(|(index, label)| {
                    option(index, label, Some(quick.chosen.contains(&index)))
                }),
            )
            .child(option(count, tr("Answer in the Chat…").into(), None))
            .children(next)
    }
}
