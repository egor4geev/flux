//! Going around the blocks, and to the file itself.

use gpui::{Context, Window};

use crate::api::{Location, MergeViewEvent};
use crate::model::merge::{Pane, Spot, char_of_line};
use crate::ui::merge::{MergeView, State};

impl MergeView {
    /// F7 / ⇧F7: the next / previous block that waits for a decision, around; with everything decided, any.
    pub(in crate::ui::merge) fn step(&mut self, forward: bool, cx: &mut Context<Self>) {
        let State::Ready(panes) = &self.state else {
            return;
        };
        if let Some(index) = panes.model.step(panes.spot, forward) {
            self.go_to(index, cx);
        }
    }

    /// Block `index` is the current one, and comes into sight.
    pub(in crate::ui::merge) fn go_to(&mut self, index: usize, cx: &mut Context<Self>) {
        self.move_to(index, true, cx);
    }

    /// Block `index` is the current one; the view stays where it is.
    pub(in crate::ui::merge) fn stand_on(&mut self, index: usize, cx: &mut Context<Self>) {
        self.move_to(index, false, cx);
    }

    /// The carets go to a block's first line on every pane.
    fn move_to(&mut self, index: usize, show: bool, cx: &mut Context<Self>) {
        let State::Ready(panes) = &mut self.state else {
            return;
        };
        let Some(block) = panes.model.blocks.get(index) else {
            return;
        };
        let lines = Pane::ALL.map(|pane| match pane.side() {
            Some(side) => block.lines(side).start,
            None => block.result.start,
        });
        for (editor, line) in panes.editors().into_iter().zip(lines) {
            editor.update(cx, |editor, cx| {
                let at = char_of_line(editor.document.text(), line);
                editor.select_range(at..at, cx);
                if !show {
                    editor.autoscroll = None;
                }
            });
        }
        panes.driver = Pane::Result;
        panes.spot = Spot { index, on: true };
        panes.forget_carets(cx);
        cx.notify();
    }

    /// F4: the file in its own tab, at the cursor's line of the result. What was decided is asked about.
    pub(in crate::ui::merge) fn jump_to_source(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let line = match &self.state {
            State::Ready(panes) => {
                let document = &panes.result.read(cx).document;
                let head = document.selection().primary().head;
                document.text().char_to_line(head)
            }
            _ => 0,
        };
        let place = Location {
            path: self.path.clone(),
            line,
            start: 0,
            end: 0,
        };
        self.leave(MergeViewEvent::OpenFile(place), window, cx);
    }
}
