//! The start page ([`Home`](super::structs::home::Home)) and the empty editor: when they show, what
//! takes them away, and what they are given to draw.

use gpui::{AnyElement, Context, Div, Window, div, prelude::*};

use super::{ShowHome, Workspace};
use crate::frame::start_screen::{self, StartScreen};

/// The start page's actions, registered on the window's root.
pub(super) fn home_actions(root: Div, cx: &mut Context<Workspace>) -> Div {
    root.on_action(cx.listener(|this, _: &ShowHome, window, cx| this.toggle_home(window, cx)))
}

impl Workspace {
    /// The start page is on the screen: the user opened it, or the window has nothing else to show.
    pub(super) fn home_shown(&self) -> bool {
        self.home.open || self.nothing_open()
    }

    /// No project, no tabs, no tool windows.
    fn nothing_open(&self) -> bool {
        self.root.is_none()
            && self.tabs.is_empty()
            && !self.terminal_open
            && !self.git_open
            && !self.flows_open
            && self.right_tool.is_none()
            && self.left_tool().is_none()
    }

    /// The mark in the title bar, the command: the start page comes over the window, or goes back
    /// to what was under it.
    fn toggle_home(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.leave_home(window, cx) || self.nothing_open() {
            return;
        }
        self.home.open = true;
        self.sync_covered(cx);
        window.focus(&self.focus_handle);
        cx.notify();
    }

    /// The start page goes and what it covered comes back, with the keyboard. `true` — it was open.
    pub(super) fn leave_home(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if !std::mem::take(&mut self.home.open) {
            return false;
        }
        self.sync_covered(cx);
        self.focus_active(window, cx);
        cx.notify();
        true
    }

    /// The start page in place of the title bar, the strips, the islands and the status bar.
    pub(super) fn render_home(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(self.render_title_bar(window, cx))
            .child(self.render_start(window, cx))
    }

    /// The editor island with no tabs.
    pub(super) fn render_empty_editor(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        self.render_start(window, cx).into_any_element()
    }

    fn render_start(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        // Shortcut hints are looked up along the focus path of the last drawn frame. When the start
        // screen appears (the last tab closed), that frame didn't have it, and the hints would stay
        // empty until something else redraws the window: draw it once more. Callbacks for the next
        // frame run before that frame is drawn, so this is scheduled from the drawing itself.
        if !self.home.drawn {
            self.home.drawn = true;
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
