//! An editor in sight twice: whose view its scroll, rows and layout are of.

use std::mem::replace;

use flux_core::TextChange;
use gpui::{Context, EntityId, Point};

use crate::ui::view::{Editor, Sight};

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
        self.behind = was != host && self.seen.contains(&was);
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
            self.seen.clear();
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

    /// The text changed: the rows of the views behind follow it.
    pub(in crate::ui::view) fn edit_views_behind(&mut self, changes: &[TextChange]) {
        for (_, sight) in &mut self.sights {
            sight.wrap.edited(self.document.text(), changes);
        }
    }
}
