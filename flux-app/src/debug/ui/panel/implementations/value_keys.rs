//! What the list of values does: the row the keyboard is at, opening and closing, the watches.

use flux_dap::VariablePath;
use gpui::prelude::*;
use gpui::{ClipboardItem, Context, Focusable, ScrollStrategy, Window};

use super::value_list::watch_of;
use crate::base::input::TextInput;
use crate::debug::Pace;
use crate::debug::ui::panel::{DebugPanel, EditedWatch, ValueRow};

impl DebugPanel {
    /// How many variables and watches there are. While the program runs there are no variables.
    pub(in crate::debug::ui::panel) fn value_counts(&self, cx: &Context<Self>) -> (usize, usize) {
        let session = self.debugger.read(cx).session();
        session.map_or((0, 0), |session| {
            // Those of a program that runs are the past.
            let past = session.pace() == Pace::Gone || session.is_over();
            let variables = if past { 0 } else { session.variables().count() };
            (variables, session.watches().len())
        })
    }

    /// The path of a row; the title and the field have none.
    fn path_at(&self, index: usize, cx: &Context<Self>) -> Option<VariablePath> {
        let (variables, watches) = self.value_counts(cx);
        let session = self.debugger.read(cx).session()?;
        let row = ValueRow::at(index, variables, watches).row(session)?;
        Some(row.path.clone())
    }

    /// The row the keyboard is at, by its place in the list.
    pub(in crate::debug::ui::panel) fn value_row(&self, cx: &Context<Self>) -> Option<usize> {
        let at = self.values.at.as_ref()?;
        let session = self.debugger.read(cx).session()?;
        let (count, _) = self.value_counts(cx);
        let mut variables = session.variables().take(count);
        let found = variables.position(|row| row.path == *at);
        found.or_else(|| {
            let watch = session.watches().iter().position(|row| row.path == *at)?;
            Some(count + 1 + watch)
        })
    }

    /// The keyboard came to the list: it is at a row, for the list to show it.
    pub(in crate::debug::ui::panel) fn enter_values(&mut self, cx: &mut Context<Self>) {
        if self.value_row(cx).is_none() {
            // Without variables the title of the watches is the first.
            self.values.at = self.path_at(0, cx).or_else(|| self.path_at(1, cx));
        }
    }

    pub(in crate::debug::ui::panel) fn move_in_values(
        &mut self,
        down: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (variables, watches) = self.value_counts(cx);
        let last = ValueRow::count(variables, watches) - 1;
        let in_field = self.values.add.focus_handle(cx).is_focused(window);
        if in_field {
            window.focus(&self.values.focus);
        }
        let at = match in_field {
            true => Some(last),
            false => self.value_row(cx),
        };
        let mut next = match at {
            Some(at) if down => at + 1,
            Some(at) => at.saturating_sub(1),
            None => 0,
        };
        // The title isn't a place to be at.
        if next == variables {
            next = match down {
                true => next + 1,
                false => next.saturating_sub(1),
            };
        }
        let next = next.min(last);
        self.values.scroll.scroll_to_item(next, ScrollStrategy::Top);
        match self.path_at(next, cx) {
            Some(path) => self.values.at = Some(path),
            None if next == last => window.focus(&self.values.add.focus_handle(cx)),
            None => {}
        }
        cx.notify();
    }

    /// → opens the value, ← closes it, or goes to the one it is a part of.
    pub(in crate::debug::ui::panel) fn open_value(&mut self, open: bool, cx: &mut Context<Self>) {
        let Some(index) = self.value_row(cx) else {
            return;
        };
        let (variables, watches) = self.value_counts(cx);
        let Some(session) = self.debugger.read(cx).session() else {
            return;
        };
        let Some(row) = ValueRow::at(index, variables, watches).row(session) else {
            return;
        };
        let has_parts = row.scope.is_some()
            || row.more.is_some()
            || row
                .variable
                .as_ref()
                .is_some_and(|it| it.children.is_some());
        let path = row.path.clone();
        if has_parts && row.expanded != open && (open || row.more.is_none()) {
            return self
                .debugger
                .update(cx, |debugger, cx| debugger.toggle(&path, cx));
        }
        if !open {
            let mut parent = path;
            parent.0.pop();
            // A watch is a part of nothing.
            let first = parent.0.first().is_some_and(|(_, at)| *at == usize::MAX);
            if parent.0.len() > usize::from(first) {
                self.values.at = Some(parent);
                if let Some(index) = self.value_row(cx) {
                    self.values
                        .scroll
                        .scroll_to_item(index, ScrollStrategy::Top);
                }
                cx.notify();
            }
        }
    }

    /// The value the keyboard is at, whole, or its name.
    pub(in crate::debug::ui::panel) fn copy_value(&self, name: bool, cx: &mut Context<Self>) {
        let text = self.at_value(cx, |row| match (&row.variable, &row.error) {
            (Some(variable), _) if name => Some(variable.name.clone()),
            (Some(variable), _) => Some(variable.value.clone()),
            (None, Some(error)) => Some(error.clone()),
            (None, None) => None,
        });
        if let Some(text) = text {
            cx.write_to_clipboard(ClipboardItem::new_string(text));
        }
    }

    pub(in crate::debug::ui::panel) fn watch_value(&mut self, cx: &mut Context<Self>) {
        let expression = self.at_value(cx, |row| {
            let variable = row.variable.as_ref()?;
            Some(
                variable
                    .expression
                    .as_ref()
                    .unwrap_or(&variable.name)
                    .clone(),
            )
        });
        if let Some(expression) = expression {
            self.debugger
                .update(cx, |debugger, cx| debugger.watch(&expression, cx));
        }
    }

    pub(in crate::debug::ui::panel) fn at_value<T>(
        &self,
        cx: &Context<Self>,
        what: impl FnOnce(&flux_dap::VariableRow) -> Option<T>,
    ) -> Option<T> {
        let index = self.value_row(cx)?;
        let (variables, watches) = self.value_counts(cx);
        let session = self.debugger.read(cx).session()?;
        what(ValueRow::at(index, variables, watches).row(session)?)
    }

    // --- The watches ---

    /// ⏎ in the field: the expression is watched, and the field is ready for the next one.
    pub(in crate::debug::ui::panel) fn add_watch(&mut self, cx: &mut Context<Self>) {
        let expression = self.values.add.read(cx).text();
        self.debugger
            .update(cx, |debugger, cx| debugger.watch(&expression, cx));
        self.values
            .add
            .update(cx, |field, cx| field.set_text("", cx));
        let (variables, watches) = self.value_counts(cx);
        let last = ValueRow::count(variables, watches) - 1;
        self.values.scroll.scroll_to_item(last, ScrollStrategy::Top);
    }

    /// F2 or a double click: the expression is changed in its place.
    pub(in crate::debug::ui::panel) fn edit_watch(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let session = self.debugger.read(cx).session();
        let watch = session.and_then(|session| session.state().watches().get(index));
        let Some(expression) = watch.map(|watch| watch.expression.clone()) else {
            return;
        };
        let input = cx.new(|cx| {
            let mut input = TextInput::new("", cx).code().compact();
            input.begin_with(&expression, cx);
            input.select_all(cx);
            input
        });
        let focus = input.focus_handle(cx);
        // Going elsewhere keeps what was typed, as a name in the tree does.
        let left = cx.on_focus_out(&focus, window, |this, _, window, cx| {
            this.end_editing(true, window, cx)
        });
        window.focus(&focus);
        self.values.edited = Some(EditedWatch {
            index,
            input,
            _left: left,
        });
        cx.notify();
    }

    pub(in crate::debug::ui::panel) fn end_editing(
        &mut self,
        keep: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(edited) = self.values.edited.take() else {
            return;
        };
        if edited.input.focus_handle(cx).is_focused(window) {
            window.focus(&self.values.focus);
        }
        if keep {
            let expression = edited.input.read(cx).text();
            self.debugger.update(cx, |debugger, cx| {
                debugger.change_watch(edited.index, &expression, cx)
            });
            // The row has the new expression for its name; an emptied one is gone.
            let (variables, watches) = self.value_counts(cx);
            if edited.index < watches {
                self.values.at = self.path_at(variables + 1 + edited.index, cx);
            }
        }
        cx.notify();
    }

    /// The watch the keyboard is at.
    pub(in crate::debug::ui::panel) fn watch_here(&self, cx: &Context<Self>) -> Option<usize> {
        self.at_value(cx, watch_of)
    }

    pub(in crate::debug::ui::panel) fn remove_watch(
        &mut self,
        index: usize,
        cx: &mut Context<Self>,
    ) {
        let here = self.watch_here(cx) == Some(index);
        self.debugger
            .update(cx, |debugger, cx| debugger.remove_watch(index, cx));
        if here {
            let (variables, watches) = self.value_counts(cx);
            let next = watches.checked_sub(1).map(|last| index.min(last));
            self.values.at = next.and_then(|next| self.path_at(variables + 1 + next, cx));
        }
        cx.notify();
    }
}
