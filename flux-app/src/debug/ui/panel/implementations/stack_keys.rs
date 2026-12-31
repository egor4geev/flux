//! What the list of calls does: which rows it has, the call in front, the keys.

use std::rc::Rc;

use flux_dap::{DebugThread, StackFrame, ThreadId};
use gpui::{Context, ScrollStrategy};

use crate::debug::api::DebugPanelEvent;
use crate::debug::model::stack_rows::{StackRow, ThreadCalls, stack_rows};
use crate::debug::ui::panel::DebugPanel;
use crate::debug::{Pace, Stack};

impl DebugPanel {
    /// The threads and the rows of the list made of them.
    pub(in crate::debug::ui::panel) fn stack_rows(
        &self,
        cx: &Context<Self>,
    ) -> (Rc<Stack>, Rc<Vec<StackRow>>) {
        let debugger = self.debugger.read(cx);
        let Some(session) = debugger
            .session()
            .filter(|it| it.pace() != Pace::Gone && !it.is_over())
        else {
            return Default::default();
        };
        let stack = session.stack().into_owned();
        let threads: Vec<_> = (stack.threads.iter())
            .map(|thread| ThreadCalls {
                calls: stack.calls.get(&thread.id).map_or(&[], Vec::as_slice),
                more: stack.more.contains(&thread.id),
                open: self.is_open(&stack, thread.id),
            })
            .collect();
        let rows = stack_rows(&threads, stack.frame, &self.stack.unfolded);
        (Rc::new(stack), Rc::new(rows))
    }

    /// Whether the calls of a thread are shown.
    pub(in crate::debug::ui::panel) fn is_open(&self, stack: &Stack, thread: ThreadId) -> bool {
        let by_hand = self.stack.open.get(&thread).copied();
        by_hand.unwrap_or(stack.thread == Some(thread))
    }

    /// The row the keyboard is at.
    pub(in crate::debug::ui::panel) fn stack_row(
        &self,
        stack: &Stack,
        rows: &[StackRow],
    ) -> Option<usize> {
        let front = || {
            rows.iter().position(|row| {
                let frame = frame_of(stack, row);
                frame.is_some_and(|frame| Some(frame.id) == stack.frame)
            })
        };
        self.stack.at.filter(|at| *at < rows.len()).or_else(front)
    }

    /// The program stands at another place: its call is in sight.
    pub(in crate::debug::ui::panel) fn show_call_in_front(&self, cx: &Context<Self>) {
        let (stack, rows) = self.stack_rows(cx);
        if let Some(row) = self.stack_row(&stack, &rows) {
            self.stack.scroll.scroll_to_item(row, ScrollStrategy::Top);
        }
    }

    pub(in crate::debug::ui::panel) fn move_in_stack(
        &mut self,
        down: bool,
        cx: &mut Context<Self>,
    ) {
        let (stack, rows) = self.stack_rows(cx);
        let last = rows.len().saturating_sub(1);
        let next = match self.stack_row(&stack, &rows) {
            Some(at) if down => (at + 1).min(last),
            Some(at) => at.saturating_sub(1),
            None => 0,
        };
        self.stack.at = Some(next);
        self.stack.scroll.scroll_to_item(next, ScrollStrategy::Top);
        // The values and the code follow the calls as the keyboard goes through them.
        if let Some(frame) = rows.get(next).and_then(|row| frame_of(&stack, row))
            && !frame.label
        {
            let id = frame.id;
            self.debugger
                .update(cx, |debugger, cx| debugger.select_frame(id, cx));
        }
        cx.notify();
    }

    /// A row was clicked, or ⏎ was pressed at it.
    pub(in crate::debug::ui::panel) fn press_stack_row(
        &mut self,
        index: usize,
        to_code: bool,
        cx: &mut Context<Self>,
    ) {
        let (stack, rows) = self.stack_rows(cx);
        let Some(row) = rows.get(index).copied() else {
            return;
        };
        self.stack.at = Some(index);
        match row {
            StackRow::Thread(thread) => {
                let thread = stack.threads[thread].id;
                match stack.calls.contains_key(&thread) {
                    true => self.open_thread(&stack, thread, !self.is_open(&stack, thread)),
                    // Its calls are read when it comes in front.
                    false => {
                        self.stack.open.remove(&thread);
                        self.stack.at = None;
                        self.debugger
                            .update(cx, |debugger, cx| debugger.select_thread(thread, cx));
                    }
                }
            }
            StackRow::Libraries { .. } => {
                if let Some(first) = frame_of(&stack, &row) {
                    self.stack.unfolded.insert(first.name.clone());
                }
            }
            StackRow::More(thread) => {
                let thread = stack.threads[thread].id;
                self.debugger
                    .update(cx, |debugger, _| debugger.more_frames(thread));
            }
            StackRow::Call { .. } => {
                if let Some(frame) = frame_of(&stack, &row).filter(|frame| !frame.label) {
                    let id = frame.id;
                    // From now on it is the call in front, wherever the rows go.
                    self.stack.at = None;
                    self.debugger
                        .update(cx, |debugger, cx| debugger.select_frame(id, cx));
                    if to_code {
                        cx.emit(DebugPanelEvent::OpenCode);
                    }
                }
            }
        }
        cx.notify();
    }

    fn open_thread(&mut self, stack: &Stack, thread: ThreadId, open: bool) {
        match open == (stack.thread == Some(thread)) {
            true => self.stack.open.remove(&thread),
            false => self.stack.open.insert(thread, open),
        };
    }

    /// → opens a thread or a fold, ← closes the thread the row is in.
    pub(in crate::debug::ui::panel) fn open_stack_row(
        &mut self,
        open: bool,
        cx: &mut Context<Self>,
    ) {
        let (stack, rows) = self.stack_rows(cx);
        let Some(at) = self.stack_row(&stack, &rows) else {
            return;
        };
        match rows[at] {
            StackRow::Thread(thread) => {
                let id = stack.threads[thread].id;
                match stack.calls.contains_key(&id) {
                    true => self.open_thread(&stack, id, open),
                    false if open => return self.press_stack_row(at, false, cx),
                    false => {}
                }
            }
            StackRow::Libraries { .. } | StackRow::More(_) if open => {
                return self.press_stack_row(at, false, cx);
            }
            StackRow::Call { thread, .. }
            | StackRow::Libraries { thread, .. }
            | StackRow::More(thread)
                if !open =>
            {
                let row = rows.iter().position(|row| *row == StackRow::Thread(thread));
                self.stack.at = row;
            }
            _ => {}
        }
        cx.notify();
    }
}

/// The call of a row; of a fold — its first.
pub(super) fn frame_of<'a>(stack: &'a Stack, row: &StackRow) -> Option<&'a StackFrame> {
    let (thread, call) = match *row {
        StackRow::Call { thread, call } => (thread, call),
        StackRow::Libraries { thread, from, .. } => (thread, from),
        StackRow::Thread(_) | StackRow::More(_) => return None,
    };
    let thread: &DebugThread = stack.threads.get(thread)?;
    stack.calls.get(&thread.id)?.get(call)
}
