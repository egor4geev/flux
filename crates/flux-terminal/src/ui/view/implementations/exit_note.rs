//! The line under the output of a program that has ended.

use gpui::prelude::*;
use gpui::{ClickEvent, Context, Div, Window, div, px};

use crate::actions::ClosePane;
use crate::model::exit_text::exit_text;
use crate::ui::view::TerminalView;
use flux_base::components as ui;
use flux_base::i18n::tr;
use flux_base::icons::{IconName, icon};
use flux_base::theme::{self, Theme};

const HEIGHT: f32 = 34.;

/// The buttons of the line are smaller than those of a dialog.
const BUTTON_HEIGHT: f32 = 24.;

impl TerminalView {
    /// How the program ended — or why it didn't start again — with Restart and Close (whoever hosts the terminal
    /// has its own). It stays for a command whose output is kept and for a shell that failed right after it started.
    pub(in crate::ui::view) fn render_exit_note(
        &self,
        window: &Window,
        cx: &Context<Self>,
    ) -> Option<Div> {
        let code = self.exited?;
        let ui = Theme::ui(cx);
        let (message, glyph, tone) = match (&self.restart_error, code) {
            (Some(reason), _) => (reason.to_string(), IconName::Error, ui.error),
            (None, Some(0)) => (exit_text(code), IconName::CheckCircle, ui.success),
            (None, _) => (exit_text(code), IconName::Warning, ui.warning),
        };
        let close_keys = ui::shortcut_in(&ClosePane, &self.focus_handle, window, cx);
        let button = |id: &'static str, label: &'static str| {
            ui::text_button(id, tr(label), false, ui)
                .h(px(BUTTON_HEIGHT))
                .px(px(9.))
                .text_size(px(12.))
        };
        Some(
            div()
                .flex_none()
                .h(px(HEIGHT))
                .pl(px(16.))
                .pr(px(10.))
                .flex()
                .items_center()
                .gap(px(6.))
                .border_t_1()
                .border_color(ui.divider)
                .font_family(theme::ui_font())
                .text_size(px(12.))
                .text_color(ui.text_soft)
                .child(icon(glyph, tone).size(px(14.)).flex_none())
                .child(div().flex_1().min_w_0().truncate().child(message))
                .when(!self.is_hosted(), |note| {
                    note.child(button("terminal-restart", "Restart").on_click(
                        cx.listener(|this, _: &ClickEvent, window, cx| this.restart(window, cx)),
                    ))
                    .child(
                        button("terminal-ended-close", "Close")
                            .tooltip(ui::tooltip(tr("Close"), close_keys))
                            // To whoever holds the terminal: its group, the page of the first run.
                            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                                window.focus(&this.focus_handle);
                                window.dispatch_action(Box::new(ClosePane), cx);
                            })),
                    )
                }),
        )
    }
}
