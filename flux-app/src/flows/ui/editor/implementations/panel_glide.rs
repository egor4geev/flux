use std::time::Instant;

use gpui::Window;

use crate::base::motion;
use crate::flows::ui::editor::PanelGlide;

impl PanelGlide {
    pub(in crate::flows::ui::editor) fn new(open: bool) -> Self {
        let v = if open { 1.0 } else { 0.0 };
        Self {
            open,
            from: v,
            to: v,
            since: Instant::now(),
        }
    }

    fn current(&self) -> (f32, bool) {
        if self.from == self.to {
            return (self.to, true);
        }
        let (t, done) = motion::SMOOTH.at(self.since.elapsed());
        if done {
            (self.to, true)
        } else {
            (motion::lerp(self.from, self.to, t), false)
        }
    }

    pub(in crate::flows::ui::editor) fn sample(&mut self, open: bool, window: &Window) -> f32 {
        if self.open != open {
            let (cur, _) = self.current();
            self.open = open;
            self.to = if open { 1.0 } else { 0.0 };
            if motion::enabled() {
                self.from = cur;
                self.since = Instant::now();
            } else {
                self.from = self.to;
            }
        }
        if !motion::enabled() || self.from == self.to {
            self.from = self.to;
            return self.to;
        }
        let (val, done) = self.current();
        if done {
            self.from = self.to;
            self.to
        } else {
            window.request_animation_frame();
            val
        }
    }
}
