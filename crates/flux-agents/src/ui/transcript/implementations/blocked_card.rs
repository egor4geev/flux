//! The card of a call Flux has refused because of a text from outside: calm, it is a protection and
//! not a failure. It is made of the step alone, so it is the same in a chat of another day.

use flux_agent::{EntryId, ToolEntry};
use gpui::prelude::*;
use gpui::{AnyElement, FontWeight, div, px};

use crate::api::TaintSource;
use crate::model::transcript::{FoldKey, blocked_by, clip_chars, run_tool, wanted, why_blocked};
use crate::ui::blocks::{self, step_chevron};
use crate::ui::transcript::Renderer;
use flux_base::components::{self as ui_kit, RADIUS_MD, RADIUS_SM};
use flux_base::i18n::tr;
use flux_base::icons::{IconName, icon};
use flux_base::theme::{self, UiColors};

const WANTED_CHARS: usize = 600;

impl Renderer<'_> {
    pub(in crate::ui::transcript) fn tool_or_blocked(
        &self,
        id: EntryId,
        tool: &ToolEntry,
    ) -> AnyElement {
        match blocked_by(tool) {
            Some(source) => self.blocked_card(id, tool, &source),
            None => self.tool(id, tool),
        }
    }

    fn blocked_card(&self, id: EntryId, tool: &ToolEntry, source: &TaintSource) -> AnyElement {
        let ui = self.ui;
        let expanded = self.state.expanded(id, false);
        let folding = self.state.folding(FoldKey::Entry(id), false).is_some();
        let details = (expanded || folding)
            .then(|| self.details_body(id, tool))
            .flatten()
            .map(|body| blocks::step_body().child(body).into_any_element());
        let head = div()
            .id(("claude-blocked", id))
            .w_full()
            .min_w_0()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_x(px(8.))
            .gap_y(px(4.))
            .cursor_pointer()
            .on_click(self.toggle(id, expanded))
            .child(icon(IconName::Lock, ui.warning).size(px(14.)))
            .child(
                div()
                    .flex_none()
                    .text_size(px(theme::TEXT_MD))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(ui.foreground)
                    .child(tr("The call is blocked")),
            )
            .children(run_tool(tool).map(|name| {
                ui_kit::tag(name.to_string(), ui)
                    .font_family(theme::code_font())
                    .max_w_full()
            }))
            .child(step_chevron(expanded, ui));
        let wanted = clip_chars(&wanted(self.model, tool), WANTED_CHARS);
        let line = |text: String| {
            div()
                .w_full()
                .min_w_0()
                .text_size(px(theme::TEXT_SM))
                .text_color(ui.text_soft)
                .child(text)
        };
        div()
            .w_full()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(px(7.))
            .px(px(12.))
            .py(px(10.))
            .rounded(px(RADIUS_MD))
            .bg(ui.elevated)
            .border_1()
            .border_color(UiColors::tint(ui.warning, 0.3))
            .child(head)
            .when(!wanted.is_empty(), |card| {
                card.child(
                    div()
                        .w_full()
                        .min_w_0()
                        .px(px(9.))
                        .py(px(6.))
                        .rounded(px(RADIUS_SM))
                        .bg(ui.editor)
                        .font_family(theme::code_font())
                        .text_size(px(theme::TEXT_SM))
                        .text_color(ui.foreground)
                        .child(wanted),
                )
            })
            .child(line(why_blocked(source)))
            .child(line(
                tr("Still available: the configurations, the output of the runs, the call stack and the variables.").to_string(),
            ))
            .children(self.fold(id, expanded, details))
            .into_any_element()
    }
}
