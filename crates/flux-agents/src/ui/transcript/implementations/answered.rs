//! What the user answered, as the conversation keeps it: a permission in a quiet line, the plan
//! and the agent's questions as they were, with the answers.

use flux_agent::{EntryId, ToolCall, ToolEntry, ToolState};
use gpui::prelude::*;
use gpui::{AnyElement, div, px};

use crate::model::cards::{declined_run, feedback_of};
use crate::model::console::strip_recommended_markers;
use crate::model::transcript::{
    FoldKey, clip_chars, run_tool, tool_summary, wanted_name, was_declined,
};
use crate::ui::blocks::{self, ask_head, plan_steps, question_answer, step_chevron};
use crate::ui::transcript::{Renderer, state_mark};
use flux_base::components::RADIUS_XS;
use flux_base::i18n::{tr, trf};
use flux_base::icons::IconName;
use flux_base::theme;

impl Renderer<'_> {
    /// What the user answered about a run in this chat, for the closed line of its steps.
    pub(in crate::ui::transcript) fn answered(&self, tool: &ToolEntry) -> Option<String> {
        let decision = self.state.decisions.get(&tool.tool_use_id);
        let going = matches!(tool.state, ToolState::Running | ToolState::Waiting);
        decision
            .filter(|decision| decision.runs)
            .map(|decision| decision.label_of_run(going))
    }

    /// "Allowed · cargo update · …" under a call the user let go in this chat.
    pub(in crate::ui::transcript) fn allowed(&self, tool: &ToolEntry) -> Option<AnyElement> {
        let decision = self.state.decisions.get(&tool.tool_use_id)?;
        decision.allowed.then(|| {
            let going = matches!(tool.state, ToolState::Running | ToolState::Waiting);
            let label = match decision.runs {
                true => decision.label_of_run(going),
                false => decision.label(),
            };
            blocks::note(IconName::Check, self.ui.success, label, self.ui).into_any_element()
        })
    }

    /// A refused call in one line, with the user's words; what the agent was told opens under it.
    pub(in crate::ui::transcript) fn declined(&self, id: EntryId, tool: &ToolEntry) -> AnyElement {
        let ui = self.ui;
        let told = tool.result.as_ref().map(|result| result.text.trim());
        let label = match self.state.decisions.get(&tool.tool_use_id) {
            Some(decision) => decision.label(),
            None if run_tool(tool).is_some() => declined_run(&wanted_name(self.model, tool)),
            None => {
                let subject = tool_summary(tool, self.root, self.tasks).detail;
                let reason = told
                    .and_then(feedback_of)
                    .map(|text| format!(" · «{text}»"));
                let subject = match subject.is_empty() {
                    true => subject,
                    false => format!(" · {subject}"),
                };
                format!("{}{subject}{}", tr("Declined"), reason.unwrap_or_default())
            }
        };
        // The user's own words are on the line; a rule's or a hook's reason opens under it.
        let told = told
            .filter(|text| !text.is_empty() && feedback_of(text).is_none() && !was_declined(tool));
        let expanded = told.is_some() && self.state.expanded(id, false);
        let line = div()
            .id(("claude-declined", id))
            .min_h(px(28.))
            .min_w_0()
            .px(px(6.))
            .flex()
            .items_center()
            .gap(px(8.))
            .rounded(px(RADIUS_XS))
            .child(blocks::note(IconName::Close, ui.error, label, ui).text_color(ui.error))
            .when(told.is_some(), |line| {
                line.cursor_pointer()
                    .hover(move |style| style.bg(ui.hover))
                    .child(step_chevron(expanded, ui))
                    .on_click(self.toggle(id, expanded))
            });
        let folding = self.state.folding(FoldKey::Entry(id), false).is_some();
        let body = told.filter(|_| expanded || folding).map(|text| {
            blocks::step_body()
                .text_size(px(theme::TEXT_SM))
                .text_color(ui.text_muted)
                .child(clip_chars(text.trim_start_matches("Error: "), 600))
                .into_any_element()
        });
        div()
            .w_full()
            .min_w_0()
            .flex()
            .flex_col()
            .child(line)
            .children(self.fold(id, expanded, body))
            .into_any_element()
    }

    /// The plan the agent proposed: its steps and what came of it.
    pub(in crate::ui::transcript) fn plan(&self, id: EntryId, tool: &ToolEntry) -> AnyElement {
        let ui = self.ui;
        let expanded = self.state.expanded(id, true);
        let head = ask_head(
            IconName::Plan,
            ui.text_muted,
            trf("{0}'s plan", &[&self.descriptor.name]),
            None,
            ui,
        );
        let head = div()
            .id(("claude-plan", id))
            .min_h(px(26.))
            .flex()
            .items_center()
            .gap(px(8.))
            .cursor_pointer()
            .child(head)
            .child(step_chevron(expanded, ui))
            .on_click(self.toggle(id, expanded));
        let body = self.state.texts.get(&id).map(|parsed| {
            plan_steps(&parsed.blocks, ui.text_soft, self.theme)
                .pt(px(4.))
                .into_any_element()
        });
        let decision = self.state.decisions.get(&tool.tool_use_id);
        let outcome = match tool.state {
            ToolState::Denied => {
                let told = tool
                    .result
                    .as_ref()
                    .and_then(|result| feedback_of(&result.text));
                let words = decision
                    .and_then(|decision| decision.note.as_deref())
                    .or(told);
                let label = match words {
                    Some(words) => trf("To change in the plan: {0}", &[&words]),
                    None => tr("The plan isn't approved").to_string(),
                };
                blocks::note(IconName::Pencil, ui.text_muted, label, ui).into_any_element()
            }
            ToolState::Failed | ToolState::Interrupted => {
                state_mark(tool.state, ui).unwrap_or_else(|| div().into_any_element())
            }
            _ => {
                let mut label = tr("The plan is approved").to_string();
                if let Some(note) = decision.and_then(|decision| decision.note.as_deref()) {
                    label = format!("{label} · {note}");
                }
                blocks::note(IconName::Check, ui.success, label, ui).into_any_element()
            }
        };
        div()
            .w_full()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(px(6.))
            .child(head)
            .children(self.fold(id, expanded, body))
            .child(outcome)
            .into_any_element()
    }

    /// What the agent asked and what the user answered.
    pub(in crate::ui::transcript) fn questions(&self, id: EntryId, tool: &ToolEntry) -> AnyElement {
        let ui = self.ui;
        let ToolCall::AskUserQuestion { questions } = &tool.call else {
            return div().into_any_element();
        };
        let answers = tool
            .result
            .as_ref()
            .and_then(|result| result.structured.as_ref())
            .and_then(|result| result["answers"].as_object());
        let rows = questions.iter().map(|question| {
            let answer = answers
                .and_then(|answers| answers.get(&question.question))
                .and_then(|answer| answer.as_str())
                .map_or("—", |answer| answer);
            let marks = self.marks(id);
            let marks = marks.map(|marks| marks.highlights(&question.question));
            div()
                .py(px(3.))
                .text_size(px(theme::TEXT_MD))
                .text_color(ui.text_muted)
                .child(question_answer(
                    &question.question,
                    &strip_recommended_markers(answer),
                    marks.unwrap_or_default(),
                    ui,
                ))
        });
        let outcome = match tool.state {
            ToolState::Denied | ToolState::Failed | ToolState::Interrupted => blocks::note(
                IconName::Close,
                ui.text_muted,
                tr("Left without an answer"),
                ui,
            ),
            _ => blocks::note(IconName::Check, ui.success, tr("The answers are sent"), ui),
        };
        let head = ask_head(
            IconName::Question,
            ui.text_muted,
            trf("{0} asked", &[&self.descriptor.name]),
            None,
            ui,
        );
        div()
            .w_full()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(px(2.))
            .child(head)
            .children(rows)
            .child(outcome.pt(px(4.)))
            .into_any_element()
    }
}
