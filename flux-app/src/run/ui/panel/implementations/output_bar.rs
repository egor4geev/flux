//! The bar over the output: whose it is, how that test ended, and what can be done with it.

use flux_run::{TestId, TestStatus};
use gpui::prelude::*;
use gpui::{AnyElement, Context, Div, FontWeight, Hsla, Stateful, div, px};

use super::choosing::{can_run_one, is_whole_file};
use super::labels::{run_state, test_state};
use crate::base::components as ui;
use crate::base::icons::{IconName, icon};
use crate::base::theme::{self, Theme, UiColors};
use crate::i18n::tr;
use crate::run::api::RunPanelEvent;
use crate::run::model::tabs::RunTab;
use crate::run::ui::panel::{ListSpot, RunPanel};

impl RunPanel {
    pub(in crate::run::ui::panel) fn render_output_bar(
        &self,
        tab: &RunTab,
        cx: &Context<Self>,
    ) -> Div {
        let ui = Theme::ui(cx);
        let test = tab.shown.as_ref();
        let status = match test {
            Some(test) => tab.tests.as_ref().and_then(|run| run.status(test)),
            None if tab.is_active() => Some(TestStatus::Running),
            None if tab.is_stopped() => Some(TestStatus::Skipped),
            None if tab.is_failed() => Some(TestStatus::Failed),
            None if tab.is_skipped() => Some(TestStatus::Skipped),
            None => Some(TestStatus::Passed),
        };
        let state = match test {
            Some(test) => {
                let time = tab.tests.as_ref().and_then(|run| run.time(test));
                status.map(|status| test_state(status, time))
            }
            None => Some(run_state(tab)),
        };
        let color = match status {
            Some(TestStatus::Passed) => ui.success,
            Some(TestStatus::Failed) => ui.error,
            Some(TestStatus::Running) => ui.accent,
            Some(TestStatus::Skipped) | None => ui.text_muted,
        };
        let title = match test {
            None => tr("All tests").to_string(),
            Some(test) if is_whole_file(test) => tr("The file didn’t run").to_string(),
            Some(test) => test.name().to_string(),
        };
        let run = tab.tests.as_ref();
        let whole = test.and_then(|test| Some(run?.group_label(test)));
        let whole = whole.unwrap_or_else(|| tab.request.config.command.clone());
        let failed = test.filter(|_| status == Some(TestStatus::Failed));
        div()
            .flex_none()
            .px(px(10.))
            .py(px(7.))
            .flex()
            .items_center()
            .gap(px(7.))
            .border_b_1()
            .border_color(ui.divider)
            .text_color(ui.foreground)
            .child(
                div()
                    .id("run-output-title")
                    .flex_initial()
                    .min_w(px(40.))
                    .truncate()
                    .font_family(theme::code_font())
                    .text_size(px(theme::TEXT_SM))
                    .font_weight(FontWeight::MEDIUM)
                    .tooltip(ui::tooltip(whole, None))
                    .child(title),
            )
            .children(state.map(|state| ui::badge(state, color)))
            .child(div().flex_1())
            .children(test.and_then(|test| self.render_run_one(tab, test, cx)))
            .children(test.and_then(|test| self.render_debug_one(tab, test, cx)))
            .children(failed.map(|test| self.render_handoff(tab, test, cx)))
    }

    /// Runs the shown test once more; where the command can't, all of them.
    fn render_run_one(
        &self,
        tab: &RunTab,
        test: &TestId,
        cx: &Context<Self>,
    ) -> Option<Stateful<Div>> {
        if tab.is_active() || is_whole_file(test) {
            return None;
        }
        let ui = Theme::ui(cx);
        let id = tab.id;
        let (name, about, spot) = match can_run_one(tab) {
            true => (IconName::Play, tr("Run Test"), ListSpot::Test(test.clone())),
            false => (
                IconName::Refresh,
                tr("This command can’t run single tests: run all of them"),
                ListSpot::All,
            ),
        };
        let button = ui::icon_button("run-one", name, ui)
            .tooltip(ui::tooltip(about, None))
            .on_click(cx.listener(move |this, _, _, cx| this.run_spot(id, &spot, cx)));
        Some(button)
    }

    fn render_debug_one(
        &self,
        tab: &RunTab,
        test: &TestId,
        cx: &Context<Self>,
    ) -> Option<Stateful<Div>> {
        let (id, debugged) = (tab.id, test.clone());
        self.can_debug_one(tab, test, cx).then(|| {
            ui::icon_button("debug-one", IconName::Bug, Theme::ui(cx))
                .tooltip(ui::tooltip(tr("Debug Test"), None))
                .on_click(cx.listener(move |this, _, _, cx| this.debug_test(id, &debugged, cx)))
        })
    }

    /// The button that gives a failed test to the agent, with the arrow that shows what goes; once
    /// it has gone, the way to its chat.
    fn render_handoff(&self, tab: &RunTab, test: &TestId, cx: &Context<Self>) -> AnyElement {
        let ui = Theme::ui(cx);
        let words = self.fit().wide_bar;
        if let Some(chat) = self.chat_of(tab, test) {
            return tinted("run-sent", ui.success, ui)
                .rounded(px(7.))
                .border_1()
                .child(icon(IconName::Check, ui.success).size(px(13.)))
                .when(words, |badge| badge.child(tr("Sent to chat · From Tests")))
                .tooltip(ui::tooltip(
                    match words {
                        true => tr("Open the chat"),
                        false => tr("Sent to chat · From Tests"),
                    },
                    None,
                ))
                .on_click(cx.listener(move |_, _, _, cx| cx.emit(RunPanelEvent::OpenChat(chat))))
                .into_any_element();
        }
        let id = tab.id;
        let sending = self.is_sending(id, test);
        let (sent, shown) = (test.clone(), test.clone());
        let glyph = match sending {
            true => ui::pulse_dot("run-sending", 7., ui.accent),
            false => icon(IconName::Agents, ui.accent)
                .size(px(13.))
                .into_any_element(),
        };
        div()
            .flex()
            .flex_none()
            .child(
                tinted("run-send", ui.accent, ui)
                    .rounded_l(px(7.))
                    .border_1()
                    .child(glyph)
                    .when(words, |button| button.child(tr("Send to Agent")))
                    .tooltip(ui::tooltip(tr("Send to Agent"), None))
                    .on_click(
                        cx.listener(move |this, _, _, cx| this.send_failed(id, sent.clone(), cx)),
                    ),
            )
            .child(
                tinted("run-send-card", ui.accent, ui)
                    .px(px(5.))
                    .rounded_r(px(7.))
                    .border_t_1()
                    .border_r_1()
                    .border_b_1()
                    .child(icon(IconName::ChevronDown, ui.accent).size(px(12.)))
                    .tooltip(ui::tooltip(tr("What will be sent"), None))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        if this.card().is_some() {
                            return this.close_card(window, cx);
                        }
                        this.open_card(id, shown.clone(), cx);
                        window.focus(&this.handoff.card_focus);
                    })),
            )
            .into_any_element()
    }
}

/// A button on a tint of `color`.
fn tinted(id: &'static str, color: Hsla, ui: UiColors) -> Stateful<Div> {
    div()
        .id(id)
        .flex_none()
        .h(px(26.))
        .px(px(9.))
        .flex()
        .items_center()
        .gap(px(6.))
        .whitespace_nowrap()
        .cursor_pointer()
        .bg(UiColors::tint(color, 0.18))
        .border_color(UiColors::tint(color, 0.48))
        .hover(move |style| style.bg(UiColors::tint(color, 0.28)))
        .text_size(px(theme::TEXT_SM))
        .font_weight(FontWeight::MEDIUM)
        .text_color(ui.foreground)
}
