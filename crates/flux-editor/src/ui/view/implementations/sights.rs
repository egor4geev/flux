//! An editor in sight twice: whose view its scroll, rows and layout are of.

use std::mem::{replace, take};

use flux_base::theme;
use flux_core::text::line_start;
use flux_core::{Assoc, Rope, TextChange};
use gpui::{App, Context, EntityId, Point, Window, font, px};

use crate::ui::view::{Editor, Sight};
use crate::wrap::{Anchor, WrapParams};

/// Where the start of `line` is after `changes`, which gave `text`.
fn line_after(line: usize, changes: &[TextChange], text: &Rope) -> usize {
    let mut line = line;
    for (index, change) in changes.iter().enumerate() {
        let old = &change.old_text;
        let new = changes.get(index + 1).map_or(text, |next| &next.old_text);
        let start = line_start(old, line.min(old.len_lines() - 1));
        line = new.char_to_line(change.changes.map_pos(start, Assoc::After));
    }
    line
}

impl Editor {
    /// The view `host` draws takes the keyboard and the mouse (`None` — the editor's own tab): it was
    /// pressed, or its tab came forward.
    pub fn come_forward(&mut self, host: Option<EntityId>, cx: &mut Context<Self>) {
        if self.enter(host) != host {
            cx.notify();
        }
    }

    /// Whether the view in front is a part of a host (a diff), not the editor's own tab: just the
    /// text, without the file's marks and wraps.
    pub(crate) fn is_hosted(&self) -> bool {
        self.host.is_some()
    }

    /// Makes the view `host` draws the one the scroll, the rows and the layout are of (`None` — the
    /// editor's own tab); returns whose they were. A view seen for the first time starts where the
    /// one in front is.
    pub(crate) fn enter(&mut self, host: Option<EntityId>) -> Option<EntityId> {
        let was = self.host;
        if was == host {
            return was;
        }
        let known = self.sights.iter().position(|(owner, _)| *owner == host);
        let coming = match known {
            Some(index) => self.sights.swap_remove(index).1,
            None => {
                let mut sight = Sight {
                    scroll: self.scroll,
                    ..Sight::default()
                };
                sight.wrap.reset(self.document.text());
                sight
            }
        };
        let going = self.replace_sight(coming);
        self.sights.push((was, going));
        self.host = host;
        was
    }

    fn replace_sight(&mut self, sight: Sight) -> Sight {
        Sight {
            scroll: replace(&mut self.scroll, sight.scroll),
            autoscroll: replace(&mut self.autoscroll, sight.autoscroll),
            glide: replace(&mut self.glide, sight.glide),
            glide_x: replace(&mut self.glide_x, sight.glide_x),
            glide_next: replace(&mut self.glide_next, sight.glide_next),
            layout: replace(&mut self.layout, sight.layout),
            wrap: replace(&mut self.wrap, sight.wrap),
            scrollbar: replace(&mut self.scrollbar, sight.scrollbar),
            blame_column: replace(&mut self.blame.column, sight.blame_column),
            decorations: replace(&mut self.frame_decorations, sight.decorations),
            reach: replace(&mut self.reach, sight.reach),
            host_wraps: replace(&mut self.host_wraps, sight.host_wraps),
        }
    }

    /// Does `f` with the view `host` draws, then goes back to the one in front.
    pub(crate) fn in_view<R>(
        &mut self,
        host: Option<EntityId>,
        f: impl FnOnce(&mut Self) -> R,
    ) -> R {
        let was = self.enter(host);
        let result = f(self);
        self.enter(was);
        result
    }

    /// How far the view `host` draws is scrolled.
    pub(crate) fn scroll_in(&self, host: Option<EntityId>) -> Point<f32> {
        if self.host == host {
            return self.scroll;
        }
        let known = self.sights.iter().find(|(owner, _)| *owner == host);
        known.map_or(self.scroll, |(_, sight)| sight.scroll)
    }

    /// Whether the view `host` draws left `place`, or is about to: the caret is to be shown, a jump is
    /// on its way.
    pub(crate) fn leaves(&self, host: Option<EntityId>, place: Point<f32>) -> bool {
        let known = self.sights.iter().find(|(owner, _)| *owner == host);
        let (scroll, waits) = match known {
            Some((_, sight)) => (
                sight.scroll,
                sight.autoscroll.is_some() || sight.glide.is_some() || sight.glide_x.is_some(),
            ),
            None => (
                self.scroll,
                self.autoscroll.is_some() || self.glide.is_some() || self.glide_x.is_some(),
            ),
        };
        waits || scroll != place
    }

    /// The host in front wraps the lines, `rows` of them on screen: it keeps them level with what
    /// stands beside them, so it has to know their rows before the text is drawn.
    pub(crate) fn wrap_for_host(
        &mut self,
        params: WrapParams,
        rows: usize,
        window: &Window,
        cx: &App,
    ) {
        self.host_wraps = true;
        let font = font(theme::code_font());
        let size = px(theme::font_size());
        crate::wrap::update(self, params, rows, window.text_system(), &font, size, cx);
    }

    /// Puts the view at `scroll`: whatever was taking it elsewhere is over.
    pub(crate) fn rest_at(&mut self, scroll: Point<f32>) {
        self.scroll = scroll;
        self.autoscroll = None;
        self.glide = None;
        self.glide_x = None;
    }

    /// The host is gone, and its view with it.
    pub(crate) fn forget_view(&mut self, host: EntityId) {
        if self.host == Some(host) {
            self.enter(None);
        }
        self.sights.retain(|(owner, _)| *owner != Some(host));
    }

    /// A step of drawing the view of `host` begins; returns whose view was in front, for
    /// [`Self::drawn_for`].
    pub(crate) fn draw_for(&mut self, host: Option<EntityId>) -> Option<EntityId> {
        let was = self.enter(host);
        let in_sight =
            self.seen.contains(&was) || !self.seen_over && self.seen_before.contains(&was);
        self.behind = was != host && in_sight;
        was
    }

    /// The step is over: the view that was in front is there again.
    pub(crate) fn drawn_for(&mut self, was: Option<EntityId>) {
        self.enter(was);
        self.behind = false;
    }

    /// `host` draws the editor in this frame.
    pub(crate) fn seen_by(&mut self, host: Option<EntityId>) {
        if self.seen_over {
            self.seen_before = take(&mut self.seen);
            self.seen_over = false;
        }
        self.seen.push(host);
    }

    /// Every view of this frame is known: the one in front stays there while it is in sight. `true` —
    /// another one is there now, and the next frame draws it with the keyboard.
    pub(crate) fn settle_views(&mut self) -> bool {
        self.seen_over = true;
        if self.seen.contains(&self.host) {
            return false;
        }
        let Some(&host) = self.seen.last() else {
            return false;
        };
        self.enter(host);
        true
    }

    /// The text changed: the rows of the views behind follow it, and the line at the top of each
    /// stays there.
    pub(in crate::ui::view) fn edit_views_behind(&mut self, changes: &[TextChange]) {
        let text = self.document.text();
        for (_, sight) in &mut self.sights {
            let mut top = Anchor::of(&sight.wrap, sight.scroll.y);
            sight.wrap.edited(text, changes);
            top.line = line_after(top.line, changes, text);
            sight.scroll.y = top.offset(&sight.wrap);
        }
    }
}

#[cfg(test)]
mod tests {
    use flux_core::{ChangeSet, Rope, TextChange};

    use super::line_after;

    /// `old` with its characters `from..to` replaced by `new`.
    fn change(old: &str, from: usize, to: usize, new: &str) -> (Vec<TextChange>, Rope) {
        let old_text = Rope::from_str(old);
        let edit = (from, to, Some(new.to_string()));
        let changes = ChangeSet::from_changes(old_text.len_chars(), [edit]);
        let mut text = old_text.clone();
        changes.apply(&mut text);
        (vec![TextChange { old_text, changes }], text)
    }

    #[test]
    fn a_line_goes_where_the_lines_above_it_take_it() {
        let old = "one\ntwo\nthree\nfour\n";
        let (changes, text) = change(old, 0, 0, "zero\nhalf\n");
        assert_eq!(line_after(2, &changes, &text), 4);
        let (changes, text) = change(old, 0, 4, "");
        assert_eq!(line_after(2, &changes, &text), 1);
        // Below it, nothing moves.
        let (changes, text) = change(old, 14, 14, "more\n");
        assert_eq!(line_after(2, &changes, &text), 2);
    }
}
