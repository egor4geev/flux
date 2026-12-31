//! The keys of the panel's lists and fields: they go to the list the keyboard is in.

use gpui::prelude::*;
use gpui::{Context, Div, Focusable, Window};

use crate::debug::actions as keys;
use crate::debug::api::DebugPanelEvent;
use crate::debug::ui::panel::DebugPanel;

impl DebugPanel {
    fn in_stack(&self, window: &Window, cx: &Context<Self>) -> bool {
        self.stack.focus.contains_focused(window, cx)
    }

    pub(in crate::debug::ui::panel) fn list_actions(root: Div, cx: &mut Context<Self>) -> Div {
        root.on_action(
            cx.listener(|this, _: &keys::SelectNextRow, window, cx| {
                this.move_row(true, window, cx)
            }),
        )
        .on_action(
            cx.listener(|this, _: &keys::SelectPreviousRow, window, cx| {
                this.move_row(false, window, cx)
            }),
        )
        .on_action(
            cx.listener(|this, _: &keys::OpenRow, window, cx| this.open_row(true, window, cx)),
        )
        .on_action(
            cx.listener(|this, _: &keys::CloseRow, window, cx| this.open_row(false, window, cx)),
        )
        .on_action(cx.listener(|this, _: &keys::GoToCode, window, cx| this.enter(window, cx)))
        .on_action(cx.listener(|this, _: &keys::CopyValue, _, cx| this.copy_value(false, cx)))
        .on_action(cx.listener(|this, _: &keys::CopyName, _, cx| this.copy_value(true, cx)))
        .on_action(cx.listener(|this, _: &keys::WatchValue, _, cx| this.watch_value(cx)))
        .on_action(cx.listener(|this, _: &keys::EditWatch, window, cx| {
            if let Some(watch) = this.watch_here(cx) {
                this.edit_watch(watch, window, cx);
            }
        }))
        .on_action(cx.listener(|this, _: &keys::RemoveWatch, _, cx| {
            if let Some(watch) = this.watch_here(cx) {
                this.remove_watch(watch, cx);
            }
        }))
        .on_action(cx.listener(|this, _: &keys::Confirm, window, cx| this.confirm(window, cx)))
        .on_action(cx.listener(|this, _: &keys::LeaveField, window, cx| this.leave(window, cx)))
    }

    fn move_row(&mut self, down: bool, window: &mut Window, cx: &mut Context<Self>) {
        match self.in_stack(window, cx) {
            true => self.move_in_stack(down, cx),
            false => self.move_in_values(down, window, cx),
        }
    }

    fn open_row(&mut self, open: bool, window: &mut Window, cx: &mut Context<Self>) {
        match self.in_stack(window, cx) {
            true => self.open_stack_row(open, cx),
            false => self.open_value(open, cx),
        }
    }

    /// ⏎: from a call to its code; a value opens or closes.
    fn enter(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.in_stack(window, cx) {
            let path = self.at_value(cx, |row| Some(row.path.clone()));
            if let Some(path) = path {
                self.debugger
                    .update(cx, |debugger, cx| debugger.toggle(&path, cx));
            }
            return;
        }
        let (stack, rows) = self.stack_rows(cx);
        if let Some(row) = self.stack_row(&stack, &rows) {
            self.press_stack_row(row, true, cx);
        }
    }

    /// ⏎ in a field.
    fn confirm(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let is_question = self.console.question.focus_handle(cx).is_focused(window);
        match is_question {
            true => self.ask(cx),
            false if self.values.edited.is_some() => self.end_editing(true, window, cx),
            false => self.add_watch(cx),
        }
    }

    /// Esc in a field.
    fn leave(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.console.question.focus_handle(cx).is_focused(window) {
            if !self.close_answer(cx) {
                cx.emit(DebugPanelEvent::FocusEditor);
            }
            return;
        }
        if self.values.edited.is_some() {
            return self.end_editing(false, window, cx);
        }
        self.values
            .add
            .update(cx, |field, cx| field.set_text("", cx));
        window.focus(&self.values.focus);
        cx.notify();
    }
}
