use gpui::prelude::*;
use gpui::{
    Action, App, Context, DismissEvent, Entity, EventEmitter, FocusHandle, Focusable, Render,
    Window, px,
};

use crate::actions::{OpenCompareDiff, OpenMerge, OpenSource};
use crate::log_actions::OpenCommitFile;
use crate::ui::window::{Close, GitWindow, HideWindow, LogWindow, MoveToEditor};
use flux_base::components as ui;
use flux_base::theme::Theme;

const WIDTH: f32 = 1320.;
const HEIGHT: f32 = 800.;

/// What is left of the workspace around the window.
const AROUND: (f32, f32) = (56., 92.);

impl EventEmitter<DismissEvent> for LogWindow {}

impl LogWindow {
    pub fn new(inner: Entity<GitWindow>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus_handle = cx.focus_handle();
        let subscriptions = [
            cx.observe(&inner, |_, _, cx| cx.notify()),
            cx.on_focus(&focus_handle, window, |this, window, cx| {
                this.focus_inside(window, cx)
            }),
            // The island draws the tabs again when this window is gone.
            cx.on_release(|this, cx| this.inner.update(cx, |inner, cx| inner.set_big(false, cx))),
        ];
        inner.update(cx, |inner, cx| inner.set_big(true, cx));
        // The rows get the keys at once, also while Flux itself isn't in front (no focus events
        // come then).
        cx.defer_in(window, |this, window, cx| this.focus_inside(window, cx));
        Self {
            inner,
            given_back: false,
            focus_handle,
            _subscriptions: subscriptions,
        }
    }

    /// The tabs go back to the island now, while this window is still fading out: it is empty then.
    pub fn give_back(&mut self, cx: &mut Context<Self>) {
        self.given_back = true;
        self.inner.update(cx, |inner, cx| inner.set_big(false, cx));
        cx.notify();
    }

    fn focus_inside(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.inner.update(cx, |inner, cx| inner.focus(window, cx));
    }

    /// What `action` opens is a tab under this window: it closes, and the workspace gets the action.
    fn leave_for(&mut self, action: &dyn Action, window: &mut Window, cx: &mut Context<Self>) {
        let action = action.boxed_clone();
        cx.emit(DismissEvent);
        window.defer(cx, move |window, cx| window.dispatch_action(action, cx));
    }
}

impl Focusable for LogWindow {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for LogWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ui = Theme::ui(cx);
        let size = window.viewport_size();
        let width = WIDTH.min(f32::from(size.width) - AROUND.0);
        let height = HEIGHT.min(f32::from(size.height) - AROUND.1);
        ui::window(ui)
            .key_context("GitLogWindow")
            .track_focus(&self.focus_handle)
            .w(px(width))
            .h(px(height))
            .on_action(cx.listener(|_, _: &Close, _, cx| cx.emit(DismissEvent)))
            .on_action(cx.listener(|_, _: &HideWindow, _, cx| cx.emit(DismissEvent)))
            .on_action(cx.listener(|this, action: &OpenCompareDiff, window, cx| {
                this.leave_for(action, window, cx)
            }))
            .on_action(cx.listener(|this, action: &OpenCommitFile, window, cx| {
                this.leave_for(action, window, cx)
            }))
            .on_action(cx.listener(|this, action: &OpenSource, window, cx| {
                this.leave_for(action, window, cx)
            }))
            .on_action(cx.listener(|this, action: &OpenMerge, window, cx| {
                this.leave_for(action, window, cx)
            }))
            .on_action(cx.listener(|this, action: &MoveToEditor, window, cx| {
                this.leave_for(action, window, cx)
            }))
            .when(!self.given_back, |root| root.child(self.inner.clone()))
    }
}
