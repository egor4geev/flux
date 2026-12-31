//! The console: what the program and the debugger have printed, the question to the program, the
//! parts of its last answer.

use std::ops::Range;
use std::path::Path;

use gpui::prelude::*;
use gpui::{
    AnyElement, Context, FontWeight, MouseButton, ScrollStrategy, Window, div, px, uniform_list,
};

use super::value_view::render_value;
use crate::base::components as ui;
use crate::base::icons::IconName;
use crate::base::theme::{self, Theme};
use crate::debug::actions::LeaveField;
use crate::debug::api::DebugPanelEvent;
use crate::debug::model::console_text::Voice;
use crate::debug::model::core_words::core_words;
use crate::debug::model::failures::failure;
use crate::debug::ui::panel::DebugPanel;
use crate::i18n::tr;
use crate::terminal::TerminalView;
use crate::terminal::api::TerminalViewEvent;

const ROW: f32 = 24.;

/// The parts of an answer leave the output at least the half of the console.
const ANSWER_ROWS: usize = 6;

impl DebugPanel {
    /// Brings the screen up to what was printed. Called only when the console is in sight: what
    /// nobody looks at isn't drawn.
    pub(in crate::debug::ui::panel) fn write_console(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(number) = self.debugger.read(cx).session().map(|it| it.number()) else {
            return;
        };
        if self.console.session != Some(number) {
            self.console.session = Some(number);
            self.console.explained = false;
            self.console.closed = None;
            self.console.written = Default::default();
            self.console.mine.clear();
            if let Some((screen, _)) = &self.console.screen {
                screen.update(cx, |screen, cx| screen.reset(cx));
            }
        }
        if self.console.screen.is_none() {
            let screen = TerminalView::display(self.root.clone(), window, cx);
            let links = cx.subscribe(&screen, |_, _, event, cx| {
                if let TerminalViewEvent::OpenLink(link) = event {
                    cx.emit(DebugPanelEvent::OpenLink(link.clone()));
                }
            });
            self.console.screen = Some((screen, links));
            self.console.written = Default::default();
            self.console.explained = false;
        }
        let Some(session) = self.debugger.read(cx).session() else {
            return;
        };
        let root = self.root.as_deref().unwrap_or(Path::new(""));
        let (mine, agent) = (&self.console.mine, session.agent().is_some());
        let voice = |line: &flux_dap::ConsoleLine| match session.voice(line) {
            Voice::Question if agent && !mine.contains(&line.number) => Voice::AgentQuestion,
            voice => voice,
        };
        let mut text = self
            .console
            .written
            .next(session.console(), root, voice, core_words);
        if !self.console.explained
            && let Some(failure) = failure(session.status())
        {
            self.console.explained = true;
            for line in failure.words.iter().flat_map(|words| words.lines()) {
                text.push_str(&format!("\r\n\x1b[31m{}\x1b[0m", core_words(line)));
            }
        }
        if let Some((screen, _)) = self.console.screen.as_ref().filter(|_| !text.is_empty()) {
            screen.read(cx).feed(&text);
        }
    }

    /// ⌘K.
    pub(in crate::debug::ui::panel) fn clear_console(&mut self, cx: &mut Context<Self>) {
        self.console.written.cleared();
        if let Some((screen, _)) = &self.console.screen {
            screen.update(cx, |screen, cx| screen.reset(cx));
        }
        self.debugger
            .update(cx, |debugger, cx| debugger.clear_console(cx));
        cx.notify();
    }

    /// ⏎ in the field under the output.
    pub(in crate::debug::ui::panel) fn ask(&mut self, cx: &mut Context<Self>) {
        let expression = self.console.question.read(cx).text();
        let expression = expression.trim();
        if expression.is_empty() {
            return;
        }
        self.console.asked.ask(expression);
        self.debugger
            .update(cx, |debugger, cx| debugger.evaluate(expression, cx));
        self.note_mine(cx);
        self.console
            .question
            .update(cx, |field, cx| field.set_text("", cx));
        self.console
            .parts_scroll
            .scroll_to_item(0, ScrollStrategy::Top);
    }

    /// The line of what the user has just asked.
    fn note_mine(&mut self, cx: &Context<Self>) {
        let session = self.debugger.read(cx).session();
        let line = session.and_then(|session| session.console().lines().back());
        self.console.mine.extend(line.map(|line| line.number));
    }

    /// ↑ and ↓ in it.
    pub(in crate::debug::ui::panel) fn ask_like_before(
        &mut self,
        earlier: bool,
        cx: &mut Context<Self>,
    ) {
        let now = self.console.question.read(cx).text();
        let asked = &mut self.console.asked;
        let found = match earlier {
            true => asked.earlier(&now),
            false => asked.later(),
        };
        if let Some(expression) = found.map(str::to_string) {
            self.console
                .question
                .update(cx, |field, cx| field.set_text(&expression, cx));
        }
    }

    /// The answer whose parts are under the output.
    fn opened_answer(&self, cx: &Context<Self>) -> Option<u64> {
        let answer = self.debugger.read(cx).session()?.answer_with_parts()?;
        (self.console.closed != Some(answer)).then_some(answer)
    }

    /// Esc: the parts of the answer go first. `false` — there were none.
    pub(in crate::debug::ui::panel) fn close_answer(&mut self, cx: &mut Context<Self>) -> bool {
        let opened = self.opened_answer(cx);
        if opened.is_some() {
            self.console.closed = opened;
            cx.notify();
        }
        opened.is_some()
    }

    pub(in crate::debug::ui::panel) fn render_console(&self, cx: &mut Context<Self>) -> AnyElement {
        let screen = self.console.screen.as_ref();
        let live = (self.debugger.read(cx).session())
            .is_some_and(|session| !session.is_over() && !self.is_starting(cx));
        let answer = self.opened_answer(cx);
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .children(screen.map(|(screen, _)| screen.clone())),
            )
            .children(answer.map(|answer| self.render_answer(answer, cx)))
            .children(live.then(|| self.render_question(cx)))
            .into_any_element()
    }

    fn render_question(&self, cx: &Context<Self>) -> AnyElement {
        let ui = Theme::ui(cx);
        div()
            .key_context("DebugField DebugConsole")
            .flex_none()
            .h(px(32.))
            .px(px(10.))
            .flex()
            .items_center()
            .gap(px(7.))
            .border_t_1()
            .border_color(ui.divider)
            .font_family(theme::code_font())
            .child(
                div()
                    .flex_none()
                    .text_size(px(theme::TEXT_SM))
                    .font_weight(FontWeight::BOLD)
                    .text_color(ui.accent)
                    .child(">"),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(self.console.question.clone()),
            )
            .into_any_element()
    }

    /// The answer as a tree: a click opens what it is made of.
    fn render_answer(&self, answer: u64, cx: &mut Context<Self>) -> AnyElement {
        let ui = Theme::ui(cx);
        let session = self.debugger.read(cx).session();
        let count = session.map_or(0, |it| it.state().console_rows(answer).len());
        let list = uniform_list(
            "debug-answer",
            count,
            cx.processor(move |this, range: Range<usize>, _: &mut Window, cx| {
                range
                    .map(|index| {
                        div()
                            .w_full()
                            .h(px(ROW))
                            .children(this.render_answer_row(answer, index, cx))
                    })
                    .collect::<Vec<_>>()
            }),
        )
        .track_scroll(self.console.parts_scroll.clone())
        .size_full();
        div()
            .relative()
            .flex_none()
            .h(px(ROW * count.min(ANSWER_ROWS) as f32 + 9.))
            .py(px(4.))
            .px(px(6.))
            .border_t_1()
            .border_color(ui.divider)
            .child(list)
            .child(
                div().absolute().top(px(6.)).right(px(8.)).child(
                    ui::icon_button("debug-answer-close", IconName::Close, ui)
                        .size(px(20.))
                        .tooltip(ui::tooltip(tr("Close"), ui::shortcut_for(&LeaveField, cx)))
                        .on_mouse_down(MouseButton::Left, ui::keep_focus)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.close_answer(cx);
                        })),
                ),
            )
            .into_any_element()
    }

    fn render_answer_row(
        &self,
        answer: u64,
        index: usize,
        cx: &Context<Self>,
    ) -> Option<AnyElement> {
        let session = self.debugger.read(cx).session()?;
        let mut row = session.state().console_rows(answer).get(index)?.clone();
        if index == 0 {
            // The answer itself: what was asked is a line above it.
            row.name.clear();
        }
        let path = row.path.clone();
        let look = render_value(index, &row, None, Theme::ui(cx), cx)
            .on_mouse_down(MouseButton::Left, ui::keep_focus)
            .on_click(cx.listener(move |this, _, _, cx| {
                this.debugger
                    .update(cx, |debugger, cx| debugger.toggle(&path, cx))
            }));
        Some(look.into_any_element())
    }
}
