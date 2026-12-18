use std::time::Instant;

use gpui::Window;

use crate::workspace::islands::{IslandFrame, IslandGlide};

impl<K: Copy + PartialEq> IslandGlide<K> {
    pub(in crate::workspace) fn new() -> Self {
        Self {
            shown: None,
            from: 0.,
            to: 0.,
            since: Instant::now(),
            leaving: None,
            replaced: None,
        }
    }

    /// The share of its size the island takes now, and whether the glide has ended.
    fn value(&self) -> (f32, bool) {
        if self.from == self.to {
            return (self.to, true);
        }
        let (t, done) = crate::base::motion::SMOOTH.at(self.since.elapsed());
        if done {
            (self.to, true)
        } else {
            (crate::base::motion::lerp(self.from, self.to, t), false)
        }
    }

    /// Follows what the island shows in this frame (`now`) and returns how to draw it — `None`
    /// when it is closed and its glide has ended — asking for frames while it moves.
    pub(in crate::workspace) fn frame(
        &mut self,
        now: Option<K>,
        window: &Window,
    ) -> Option<IslandFrame<K>> {
        match self.shown.replace(now) {
            None => {
                let open = if now.is_some() { 1. } else { 0. };
                (self.from, self.to) = (open, open);
            }
            Some(before) if before != now => {
                let (current, _) = self.value();
                let animate = crate::base::motion::enabled();
                match (before, now) {
                    (Some(tool), None) => {
                        (self.from, self.to, self.since) = (current, 0., Instant::now());
                        self.leaving = animate.then_some(tool);
                        self.replaced = None;
                    }
                    (None, Some(_)) => {
                        (self.from, self.to, self.since) = (current, 1., Instant::now());
                        self.leaving = None;
                    }
                    (Some(tool), Some(_)) => {
                        self.replaced = animate.then(|| (tool, Instant::now()));
                    }
                    (None, None) => {}
                }
            }
            Some(_) => {}
        }
        let (open, done) = self.value();
        if !done {
            window.request_animation_frame();
        } else if self.to == 0. {
            self.leaving = None;
        }
        if self.replaced.is_some_and(|(_, since)| {
            !crate::base::motion::running(since, crate::base::motion::FADE)
        }) {
            self.replaced = None;
        }
        let (tool, leaving) = match (now, self.leaving) {
            (Some(tool), _) => (tool, false),
            (None, Some(tool)) => (tool, true),
            (None, None) => return None,
        };
        let replaced = self.replaced.map(|(tool, since)| {
            (
                tool,
                crate::base::motion::animate(since, crate::base::motion::FADE, window),
            )
        });
        Some(IslandFrame {
            tool,
            leaving,
            open,
            replaced,
        })
    }
}
