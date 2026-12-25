use gpui::{ClipboardItem, Context, MouseDownEvent, Pixels, Point, Window};

use crate::base::selection::{self, Selection};
use crate::model::conversation::view::{quote, select_key, selectable_texts, stretch};
use crate::ui::conversation::view::{ClearSelection, Conversation, CopySelection};

impl Conversation {
    // --- Selecting a message's text ---

    /// The selection in `message`'s text: the stretch of the message's text it covers (see
    /// [`stretch`]), when it isn't empty.
    pub(in crate::ui::conversation::view) fn selection_in(
        &self,
        message: &str,
    ) -> Option<(String, std::ops::Range<usize>)> {
        let (selected, selection) = self.selection.as_ref()?;
        if selected != message || selection.is_empty() {
            return None;
        }
        let (start, end) = selection.range();
        let (text, range) = stretch(&selectable_texts(self.messages.get(message)?), start, end);
        (!range.is_empty()).then_some((text, range))
    }

    /// The selected part of `message`'s text, as copied.
    pub(in crate::ui::conversation::view) fn selected_text(&self, message: &str) -> Option<String> {
        self.selection_in(message)
            .map(|(text, range)| text[range].to_string())
    }

    /// The selected part of `message`'s text as a quote: the text without the white space around
    /// it, and where it starts in the message's text in UTF-16 code units.
    pub(in crate::ui::conversation::view) fn selected_quote(
        &self,
        message: &str,
    ) -> Option<(String, u32)> {
        let (text, range) = self.selection_in(message)?;
        quote(&text, range)
    }

    /// The mouse went down on a message: over its text a selection starts there (a double click
    /// takes the word, a triple one the part, ⇧ extends the selection), and the conversation takes
    /// the keyboard for ⌘C; over a picture or a file nothing starts.
    pub(in crate::ui::conversation::view) fn select_down(
        &mut self,
        message: &str,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let key = select_key(message);
        if !selection::in_text_rows(&self.drawn, key, event.position) {
            return;
        }
        let Some(point) = selection::point_at(&self.drawn, key, event.position) else {
            return;
        };
        let (anchor, head) = match event.click_count {
            2 => selection::word_at(&self.drawn, key, point),
            count if count >= 3 => selection::text_at(&self.drawn, key, point),
            _ => match self
                .selection
                .as_ref()
                .filter(|(selected, _)| event.modifiers.shift && selected == message)
            {
                Some((_, old)) => (old.anchor, point),
                None => (point, point),
            },
        };
        self.selection = Some((
            message.to_string(),
            Selection {
                entry: key,
                anchor,
                head,
                dragging: event.click_count <= 1,
            },
        ));
        window.focus(&self.focus_handle);
        cx.stop_propagation();
        cx.notify();
    }

    /// The mouse moved with the button down: a selection being dragged follows it (within its
    /// message, over the others and out of the feed too).
    pub(in crate::ui::conversation::view) fn drag_selection(
        &mut self,
        position: Point<Pixels>,
        cx: &mut Context<Self>,
    ) {
        let Some((_, selection)) = self.selection.as_mut() else {
            return;
        };
        if !selection.dragging {
            return;
        }
        if let Some(point) = selection::point_at(&self.drawn, selection.entry, position)
            && point != selection.head
        {
            selection.head = point;
            cx.notify();
        }
    }

    /// The button went up: the dragged selection stays; a click without a drag selects nothing.
    pub(in crate::ui::conversation::view) fn end_selection(&mut self, cx: &mut Context<Self>) {
        let Some((_, selection)) = self.selection.as_mut() else {
            return;
        };
        if !selection.dragging {
            return;
        }
        selection.dragging = false;
        if selection.is_empty() {
            self.selection = None;
        }
        cx.notify();
    }

    /// Part of `message`'s text is selected (a click that made it isn't a link's click).
    pub(in crate::ui::conversation::view) fn selects_in(&self, message: &str) -> bool {
        self.selection
            .as_ref()
            .is_some_and(|(selected, selection)| selected == message && !selection.is_empty())
    }

    pub(in crate::ui::conversation::view) fn copy_selection(
        &mut self,
        _: &CopySelection,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let text = self
            .selection
            .as_ref()
            .and_then(|(message, _)| self.selected_text(message));
        match text {
            Some(text) => cx.write_to_clipboard(ClipboardItem::new_string(text)),
            None => cx.propagate(),
        }
    }

    pub(in crate::ui::conversation::view) fn clear_selection(
        &mut self,
        _: &ClearSelection,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.selection.take().is_some() {
            cx.notify();
        } else if self.selecting.is_some() {
            self.end_selecting(cx);
        } else {
            cx.propagate();
        }
    }
}
