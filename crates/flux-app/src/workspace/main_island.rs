use gpui::{Context, Window, div, prelude::*};

use super::Workspace;
use crate::start_screen::{self, StartScreen};

impl Workspace {
    pub(super) fn render_start(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        // Shortcut hints are looked up along the focus path of the last drawn frame. When the start
        // screen appears (the last tab closed), that frame didn't have it, and the hints would stay
        // empty until something else redraws the window: draw it once more. Callbacks for the next
        // frame run before that frame is drawn, so this is scheduled from the drawing itself.
        if !self.start_drawn {
            self.start_drawn = true;
            cx.on_next_frame(window, |_, _, cx| cx.notify());
        }
        // No tab strip meanwhile: the next tabs pop in.
        self.tab_strip.clear();
        let branch = self.git.read(cx).branch_label(None);
        let screen = StartScreen {
            root: self.root.as_deref(),
            branch: branch.as_ref().map(|branch| branch.as_ref()),
            recent: &self.recent,
            notice: self.notice.as_ref(),
            loading: self.loading > 0,
        };
        div()
            .flex_1()
            .min_h_0()
            .child(start_screen::render(screen, cx))
    }
}
