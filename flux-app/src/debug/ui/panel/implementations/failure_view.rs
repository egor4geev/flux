//! The panel without a program to look at: it is being started, it couldn't be, it runs, it is over.

use flux_dap::{DebugError, DebugStatus};
use gpui::prelude::*;
use gpui::{AnyElement, Context, Div, FontWeight, Window, div, px};

use crate::base::components as ui;
use crate::base::icons::{IconName, icon};
use crate::base::theme::{self, Theme};
use crate::debug::api::DebugPanelEvent;
use crate::debug::model::core_words::{core_words, in_lines};
use crate::debug::model::failures::{Failure, WayOut, failure};
use crate::debug::ui::panel::{DebugPanel, WordsScreen};
use crate::i18n::tr;
use crate::terminal::TerminalView;

/// How much of the debugger's words is seen at once.
const LINES: usize = 7;

/// What is said is easier to read when it isn't wider, and doesn't touch the edges.
const WIDEST: f32 = 620.;
const MARGIN: f32 = 16.;

impl DebugPanel {
    /// The program doesn't run yet.
    pub(in crate::debug::ui::panel) fn is_starting(&self, cx: &Context<Self>) -> bool {
        let session = self.debugger.read(cx).session();
        session.is_some_and(|session| matches!(session.status(), DebugStatus::Starting(_)))
    }

    pub(in crate::debug::ui::panel) fn failure(&self, cx: &Context<Self>) -> Option<Failure> {
        let debugger = self.debugger.read(cx);
        let status = debugger.session()?.status();
        // The debugger may be described in the file that can't be read.
        match debugger.adapters_error() {
            Some(error) if *status == DebugStatus::Failed(DebugError::NoAdapter) => failure(
                &DebugStatus::Failed(DebugError::Settings(error.to_string())),
            ),
            _ => failure(status),
        }
    }

    /// Why there are no calls and values, in the place of them.
    pub(in crate::debug::ui::panel) fn render_hint(&self, cx: &Context<Self>) -> Div {
        let ui = Theme::ui(cx);
        let over = (self.debugger.read(cx).session()).is_none_or(|session| session.is_over());
        div()
            .flex_none()
            .px(px(10.))
            .py(px(12.))
            .text_size(px(theme::TEXT_SM))
            .line_height(px(18.))
            .text_color(ui.text_muted)
            .child(match over {
                true => tr("The program has finished."),
                false => tr(
                    "The program is running. Its calls and variables are here when it stops: press Pause or wait for a breakpoint.",
                ),
            })
    }

    pub(in crate::debug::ui::panel) fn render_nothing(&self, cx: &Context<Self>) -> AnyElement {
        self.render_hint(cx).into_any_element()
    }

    /// There is no session.
    pub(in crate::debug::ui::panel) fn render_idle(&self, cx: &Context<Self>) -> AnyElement {
        let hint = tr("Click the bug in the title bar, or the ▶ next to a test in the editor.");
        div()
            .id("debug-idle")
            .size_full()
            .overflow_y_scroll()
            .child(
                ui::empty_state(
                    IconName::Bug,
                    tr("Nothing is being debugged"),
                    hint,
                    Theme::ui(cx),
                )
                .min_h_full()
                .py_4(),
            )
            .into_any_element()
    }

    /// What goes on before the program runs.
    pub(in crate::debug::ui::panel) fn render_starting(&self, cx: &Context<Self>) -> AnyElement {
        let ui = Theme::ui(cx);
        let session = self.debugger.read(cx).session();
        let words = session.map(|session| session.words()).unwrap_or_default();
        let title = session.map(|session| session.title().to_string());
        div()
            .size_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap_2()
            .child(ui::pulse_dot("debug-starting", 9., ui.accent))
            .child(
                div()
                    .mt_1()
                    .text_size(px(14.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(ui.foreground)
                    .child(words),
            )
            .children(title.map(|title| {
                div()
                    .max_w_full()
                    .px_6()
                    .truncate()
                    .text_size(px(13.))
                    .text_color(ui.text_muted)
                    .child(title)
            }))
            .into_any_element()
    }

    /// The debugger's words are on a screen: they are selected, copied and scrolled there.
    pub(in crate::debug::ui::panel) fn write_words(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(words) = self.failure(cx).and_then(|failure| failure.words) else {
            self.words = None;
            return;
        };
        // The frame's line is a point on each side.
        let width = self.width.get().min(WIDEST) - 2. * (MARGIN + 1.);
        let columns = TerminalView::columns_in(width, window);
        let drawn = |it: &WordsScreen| it.words == words && it.columns == columns;
        if self.words.as_ref().is_some_and(drawn) {
            return;
        }
        // In another width they are written anew: what a screen wraps by itself leaves its sight.
        let screen = TerminalView::display(self.root.clone(), window, cx);
        let lines: Vec<_> = words.lines().map(core_words).collect();
        let rows = screen.update(cx, |screen, cx| {
            let text = in_lines(&lines.join("\n"), columns);
            screen.show_text(&text, columns, LINES, cx)
        });
        self.words = Some(WordsScreen {
            words,
            screen,
            columns,
            rows,
        });
    }

    /// Nothing was printed: the whole panel tells what has happened.
    pub(in crate::debug::ui::panel) fn render_failure(
        &self,
        failure: &Failure,
        window: &Window,
        cx: &Context<Self>,
    ) -> AnyElement {
        let ui = Theme::ui(cx);
        let words = self.words.as_ref().map(|words| {
            let place = TerminalView::place_for(words.columns, words.rows, window);
            div()
                .flex_none()
                .w(place.width + px(2.))
                .h(place.height + px(2.))
                .rounded(px(ui::RADIUS_SM))
                .border_1()
                .border_color(ui.divider)
                .bg(ui.editor)
                .overflow_hidden()
                .child(words.screen.clone())
        });
        div()
            .id("debug-failure")
            .size_full()
            .overflow_y_scroll()
            .child(
                div()
                    .min_h_full()
                    .w_full()
                    .max_w(px(WIDEST))
                    .mx_auto()
                    .p(px(MARGIN))
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap_2()
                    .text_center()
                    .child(icon(IconName::Warning, ui.warning).size(px(24.)))
                    .child(
                        div()
                            .text_size(px(14.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(ui.foreground)
                            .child(failure.title.clone()),
                    )
                    .child(
                        div()
                            .max_w(px(500.))
                            .text_size(px(13.))
                            .text_color(ui.text_muted)
                            .child(failure.advice.clone()),
                    )
                    // Before the debugger's words: those are long, and a low panel ends in them.
                    .child(self.render_ways(failure, cx).my_1())
                    .children(words),
            )
            .into_any_element()
    }

    /// Something was printed: a line over it.
    pub(in crate::debug::ui::panel) fn render_failure_line(
        &self,
        failure: &Failure,
        cx: &Context<Self>,
    ) -> AnyElement {
        let ui = Theme::ui(cx);
        div()
            .flex_none()
            .px(px(10.))
            .py(px(6.))
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(8.))
            .border_b_1()
            .border_color(ui.divider)
            .text_size(px(theme::TEXT_SM))
            .child(icon(IconName::Warning, ui.warning).size(px(14.)))
            .child(
                div()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(ui.foreground)
                    .child(failure.title.clone()),
            )
            .child(
                div()
                    .flex_1()
                    .min_w(px(120.))
                    .text_color(ui.text_muted)
                    .child(failure.advice.clone()),
            )
            .child(self.render_ways(failure, cx))
            .into_any_element()
    }

    fn render_ways(&self, failure: &Failure, cx: &Context<Self>) -> Div {
        let ui = Theme::ui(cx);
        let session = self.debugger.read(cx).session();
        let installs = session.is_some_and(|session| {
            matches!(
                session.status(),
                DebugStatus::Failed(DebugError::NotInstalled { .. })
            )
        });
        let buttons = failure.ways.iter().enumerate().map(|(index, way)| {
            let way = *way;
            let label = match way {
                WayOut::TryAgain if installs => tr("Install"),
                WayOut::TryAgain => tr("Try Again"),
                WayOut::EditConfiguration => tr("Edit configuration…"),
                WayOut::OpenSettings => tr("Open .flux/debug.toml"),
            };
            let button = match index {
                0 => ui::primary_button(("debug-way", index), label, true, ui),
                _ => ui::text_button(("debug-way", index), label, false, ui),
            };
            button.on_click(cx.listener(move |this, _, _, cx| this.take_way(way, cx)))
        });
        div()
            .flex()
            .flex_wrap()
            .justify_center()
            .gap_2()
            .children(buttons.collect::<Vec<_>>())
    }

    fn take_way(&mut self, way: WayOut, cx: &mut Context<Self>) {
        match way {
            WayOut::TryAgain => self
                .debugger
                .update(cx, |debugger, cx| debugger.restart(cx)),
            WayOut::EditConfiguration => {
                if let Some(session) = self.debugger.read(cx).session() {
                    let config = Box::new(session.request().config.clone());
                    cx.emit(DebugPanelEvent::Configure(config));
                }
            }
            WayOut::OpenSettings => cx.emit(DebugPanelEvent::OpenSettings),
        }
    }
}
