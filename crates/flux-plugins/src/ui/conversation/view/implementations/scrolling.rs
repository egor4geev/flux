use std::time::Instant;

use flux_plugin::api::events::UiEvent;
use flux_plugin::api::ui::History;
use gpui::{Context, ListOffset, px};

use crate::model::conversation::view::position;
use crate::ui::conversation::view::{
    COLUMN_PADDING, COLUMN_WIDTH, Conversation, LOAD_AHEAD, VISIBLE_EVERY,
};

impl Conversation {
    /// The index of a message in the feed.
    pub(in crate::ui::conversation) fn position(&self, id: &str) -> Option<usize> {
        position(&self.messages, &self.order, id)
    }

    /// Lays every message out again (the column changed: selecting messages, initial viewport
    /// width); cached heights stay as estimates until re-measured so scrolling never jumps.
    pub(in crate::ui::conversation) fn remeasure_all(&self) {
        self.list.invalidate(0..self.list.item_count());
    }

    /// Lays a message out again on the next frame while keeping its cached height in the list
    /// until then so scrolling never skips past it or jumps.
    pub(in crate::ui::conversation) fn remeasure(&self, ix: usize) {
        self.list.invalidate(ix..ix + 1);
    }

    /// Scrolls to a message and marks it for a moment.
    pub(in crate::ui::conversation) fn reveal(&mut self, id: &str) {
        if let Some(ix) = self.position(id) {
            self.list.scroll_to_reveal_item(ix);
            self.revealed = Some((id.to_string(), Instant::now()));
        }
    }

    pub(in crate::ui::conversation::view) fn scroll_to_bottom(&mut self, cx: &mut Context<Self>) {
        self.list.scroll_to(ListOffset {
            item_ix: self.list.item_count(),
            offset_in_item: px(0.),
        });
        cx.notify();
    }

    // --- What is on screen ---

    /// After the feed is laid out: the messages on screen go to the plugin (coalesced), and an
    /// end in sight asks for more history.
    pub(in crate::ui::conversation::view) fn observe_sight(&mut self, cx: &mut Context<Self>) {
        let (viewport_width, first, last, top, bottom) = {
            let sight = self.sight.borrow();
            let Some(viewport) = sight.viewport else {
                return;
            };
            let seen = sight.drawn.iter().filter(|(_, bounds)| {
                bounds.bottom() > viewport.top() && bounds.top() < viewport.bottom()
            });
            let first = seen.clone().map(|(ix, _)| *ix).min();
            let last = seen.map(|(ix, _)| *ix).max();
            let top = sight.drawn.iter().map(|(ix, _)| *ix).min();
            let bottom = sight.drawn.iter().map(|(ix, _)| *ix).max();
            (f32::from(viewport.size.width), first, last, top, bottom)
        };
        if viewport_width > 0. {
            let column = (viewport_width.min(COLUMN_WIDTH) - 2. * COLUMN_PADDING).max(120.);
            if (column - self.last_column).abs() > 0.5 {
                self.last_column = column;
                self.remeasure_all();
                cx.notify();
            }
        }
        let count = self.order.len();
        if count == 0 {
            return;
        }
        // Ask for more history before the user hits the edge so new pages splice off-screen.
        if top.is_some_and(|top| top <= LOAD_AHEAD)
            && self.older == History::More
            && !self.asked_older
        {
            self.asked_older = true;
            self.emit(UiEvent::LoadOlder, cx);
        }
        if bottom.is_some_and(|bottom| bottom + LOAD_AHEAD + 1 >= count)
            && self.newer == History::More
            && !self.asked_newer
        {
            self.asked_newer = true;
            self.emit(UiEvent::LoadNewer, cx);
        }
        let at_bottom = last == Some(count - 1) && self.newer != History::More;
        if at_bottom != self.at_bottom {
            self.at_bottom = at_bottom;
            cx.notify();
        }
        let (Some(first), Some(last)) = (first, last) else {
            return;
        };
        // Only what the user can see counts as seen (it marks messages read): not in a window in
        // the background, not out of sight. The range goes again when they can see it.
        let active = self.sight.borrow().active;
        if !active || !self.shown {
            self.visible_sent = None;
            self.visible_timer = None;
            return;
        }
        let pair = (self.order[first].clone(), self.order[last].clone());
        if self.visible_sent.as_ref() == Some(&pair) {
            self.visible_timer = None;
            return;
        }
        let since = self.visible_at.map(|at| at.elapsed());
        if since.is_none_or(|since| since >= VISIBLE_EVERY) {
            self.send_visible(pair, cx);
        } else if self.visible_timer.is_none() {
            // The latest pair goes out when its turn comes (and once the scrolling settles).
            let wait = VISIBLE_EVERY - since.unwrap_or_default();
            self.visible_timer = Some(cx.spawn(async move |this, cx| {
                cx.background_executor().timer(wait).await;
                this.update(cx, |this, cx| {
                    this.visible_timer = None;
                    this.observe_sight(cx);
                })
                .ok();
            }));
        }
    }

    pub(in crate::ui::conversation::view) fn send_visible(
        &mut self,
        pair: (String, String),
        cx: &mut Context<Self>,
    ) {
        self.visible_at = Some(Instant::now());
        self.visible_sent = Some(pair.clone());
        self.visible_timer = None;
        self.emit(UiEvent::Visible(pair), cx);
    }
}
