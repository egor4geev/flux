use flux_plugin::api::ui::MessagePart;
use gpui::prelude::*;
use gpui::{AnyElement, Context, SharedString, Window, div, px};

use crate::base::markdown::{self, Block, CodeBlock};
use crate::base::selection::Collect;
use crate::base::theme::Theme;
use crate::model::conversation::view::{
    code_parts, local_seconds, row_flags, select_key, unix_now,
};
use crate::ui::conversation::selecting;
use crate::ui::conversation::view::{
    COLUMN_PADDING, COLUMN_WIDTH, Code, Conversation, FEED_END, Look, MESSAGE_GAP, REVEAL_MARK,
    RUN_GAP, day_divider, render_notice, unread_divider,
};

impl Conversation {
    // --- Drawing ---

    /// The code block of a message part, highlighted in the background (plain until then).
    pub(in crate::ui::conversation::view) fn code_blocks(
        &mut self,
        message: &str,
        part: usize,
        code: &flux_plugin::api::ui::CodeBlock,
        cx: &mut Context<Self>,
    ) -> Vec<Block> {
        let key = (message.to_string(), part);
        if let Some(known) = self.code.get(&key)
            && known.text == code.text
        {
            return known.blocks.clone();
        }
        let block = CodeBlock {
            language: code
                .language
                .clone()
                .map(|language| language.to_lowercase()),
            text: code.text.trim_end_matches('\n').to_string(),
            highlights: Vec::new(),
        };
        let blocks = vec![Block::Code(block.clone())];
        let scopes = markdown::scopes(cx);
        let task_key = key.clone();
        let text = code.text.clone();
        let highlight = cx.spawn(async move |this, cx| {
            let highlighted = cx
                .background_executor()
                .spawn(async move {
                    let mut block = block;
                    markdown::highlight_code(&mut block, None, &scopes);
                    block
                })
                .await;
            this.update(cx, |this, cx| {
                if let Some(code) = this.code.get_mut(&task_key)
                    && code.text == text
                {
                    code.blocks = vec![Block::Code(highlighted)];
                    if let Some(ix) = this.position(&task_key.0) {
                        this.remeasure(ix);
                    }
                    cx.notify();
                }
            })
            .ok();
        });
        self.code.insert(
            key,
            Code {
                text: code.text.clone(),
                blocks: blocks.clone(),
                _highlight: highlight,
            },
        );
        blocks
    }

    pub(in crate::ui::conversation::view) fn render_item(
        &mut self,
        ix: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(id) = self.order.get(ix).cloned() else {
            return div().into_any_element();
        };
        // Code blocks first: they need `self` mutably (only the code parts are copied for that —
        // the item is drawn each frame something in the feed plays).
        let code_parts = code_parts(&self.messages[&id]);
        let codes: Vec<(usize, Vec<Block>)> = code_parts
            .into_iter()
            .map(|(part, code)| (part, self.code_blocks(&id, part, &code, cx)))
            .collect();
        let ui = Theme::ui(cx);
        let message = &self.messages[&id];
        let previous = ix
            .checked_sub(1)
            .and_then(|ix| self.order.get(ix))
            .map(|id| &self.messages[id]);
        let next = self.order.get(ix + 1).map(|id| &self.messages[id]);
        // The feed's width as of the last frame (the list's state is borrowed while it lays out).
        let width = self
            .sight
            .borrow()
            .viewport
            .map_or(0., |viewport| f32::from(viewport.size.width));
        let column = if width > 0. {
            (width.min(COLUMN_WIDTH) - 2. * COLUMN_PADDING).max(120.)
        } else {
            COLUMN_WIDTH - 2. * COLUMN_PADDING
        };
        let now = local_seconds(unix_now());
        let local = local_seconds(message.date);
        let (new_day, unread_line, first_of_run, _) = row_flags(
            message,
            previous,
            next,
            local,
            self.unread_from.as_deref(),
            &id,
        );
        let marked = self
            .revealed
            .as_ref()
            .filter(|(revealed, at)| *revealed == id && at.elapsed() < REVEAL_MARK)
            .map(|(_, at)| at.elapsed().as_secs_f32() / REVEAL_MARK.as_secs_f32());
        if marked.is_some() {
            window.request_animation_frame();
        }
        // Selecting (part 5): the circle at the row's left edge takes room from the column.
        let selecting = self.selecting.is_some();
        // The message's texts, selectable with the mouse.
        let select = Collect::new(
            select_key(&id),
            self.frame,
            self.selection.as_ref().map(|(_, selection)| selection),
            ui.selection,
            self.drawn.clone(),
        );
        let look = Look {
            ui,
            column: if selecting {
                column - selecting::CHECK_SPACE
            } else {
                column
            },
            first_of_run,
            marked,
            codes: &codes,
            select: &select,
        };
        let body = match message.parts.first() {
            Some(MessagePart::Notice(spans)) => render_notice(spans, ui),
            _ => self.render_message(message, &look, window, cx),
        };
        let sight = self.sight.clone();
        let gap = if first_of_run { MESSAGE_GAP } else { RUN_GAP };
        // While selecting, the gap above goes into the row (no line of a day or of new messages
        // there): the tints of messages selected one after another make one band.
        let gap_in_row = selecting && !new_day && !unread_line;
        div()
            .id(SharedString::from(format!("fg-item-{id}")))
            .w_full()
            .flex()
            .flex_col()
            .items_center()
            .when(!gap_in_row, |item| item.pt(px(gap)))
            .when(ix + 1 == self.order.len(), |item| item.pb(px(FEED_END)))
            .when(new_day, |item| item.child(day_divider(local, now, ui)))
            .when(unread_line, |item| item.child(unread_divider(column, ui)))
            .child({
                let body = div()
                    .w(px(look.column))
                    .on_children_prepainted(move |children, _, _| {
                        if let Some(bounds) = children.first() {
                            sight.borrow_mut().drawn.push((ix, *bounds));
                        }
                    })
                    .child(body)
                    .into_any_element();
                if selecting {
                    let top = if gap_in_row { gap } else { 0. };
                    self.render_selectable_row(&id, column, top, body, ui, cx)
                } else {
                    body
                }
            })
            .into_any_element()
    }
}
