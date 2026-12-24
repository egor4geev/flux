use gpui::prelude::*;
use gpui::{
    App, Context, DismissEvent, Entity, EventEmitter, FocusHandle, Focusable, Render, SharedString,
    Window,
};

use crate::Editor;
use crate::ui::go_to_line::{Confirm, Dismiss, GoToLine, parse_target};
use crate::ui::popup::form;
use flux_base::i18n::{tr, trf, trn};
use flux_base::input::{InputEvent, TextInput};
use flux_base::theme::Theme;

impl EventEmitter<DismissEvent> for GoToLine {}

impl GoToLine {
    pub fn new(editor: Entity<Editor>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let (line_count, current_line) = {
            let document = &editor.read(cx).document;
            let text = document.text();
            let head = document.selection().primary().head;
            (text.len_lines(), text.char_to_line(head) + 1)
        };
        let input = cx.new(|cx| TextInput::new(tr("Line number or line:column"), cx).borderless());
        let subscription = cx.subscribe_in(&input, window, |this, input, event, _, cx| {
            match event {
                InputEvent::Changed => {
                    // The error is shown as the user types, but an empty field is not an error.
                    let text = input.read(cx).text();
                    this.error = match text.trim() {
                        "" => None,
                        text => this.check(text).err(),
                    };
                    cx.notify();
                }
            }
        });
        Self {
            editor,
            input,
            line_count,
            current_line,
            error: None,
            _subscription: subscription,
        }
    }

    /// Zero-based line and column, or the error text for the hint.
    fn check(&self, text: &str) -> Result<(usize, usize), SharedString> {
        let Some(target) = parse_target(text) else {
            return Err(tr("Type a line number, or line:column").into());
        };
        if target.line > self.line_count {
            return Err(trn(
                self.line_count,
                "The file has {n} line",
                "The file has {n} lines",
            )
            .into());
        }
        Ok((
            target.line - 1,
            target.column.map_or(0, |column| column - 1),
        ))
    }

    fn confirm(&mut self, _: &Confirm, _: &mut Window, cx: &mut Context<Self>) {
        let text = self.input.read(cx).text();
        if text.trim().is_empty() {
            return cx.emit(DismissEvent);
        }
        match self.check(&text) {
            Ok((line, column)) => {
                self.editor.update(cx, |editor, cx| {
                    let position = editor.position(line, column);
                    editor.select_range(position..position, cx);
                });
                cx.emit(DismissEvent);
            }
            Err(error) => {
                self.error = Some(error);
                cx.notify();
            }
        }
    }
}

impl Focusable for GoToLine {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.input.focus_handle(cx)
    }
}

impl Render for GoToLine {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let note = match &self.error {
            Some(error) => Err(error.clone()),
            None => Ok(trf(
                "Current line {0} of {1}",
                &[&self.current_line, &self.line_count],
            )
            .into()),
        };
        form(&self.input, note, Theme::ui(cx))
            .key_context("GoToLine")
            .on_action(cx.listener(Self::confirm))
            .on_action(cx.listener(|_, _: &Dismiss, _, cx| cx.emit(DismissEvent)))
    }
}
