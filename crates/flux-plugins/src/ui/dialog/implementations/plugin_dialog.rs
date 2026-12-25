use gpui::prelude::*;
use gpui::{
    App, Context, DismissEvent, Entity, EventEmitter, FocusHandle, Focusable, Render, WeakEntity,
    Window,
};

use crate::base::actions::{FocusEditor, Hide};
use crate::ui::dialog::{CONTEXT, DialogFrame, Dismiss, PluginDialog};
use crate::view::{FocusNextField, FocusPreviousField, PluginView};
use crate::{PluginStore, ToolKey};

impl EventEmitter<DismissEvent> for PluginDialog {}

impl PluginDialog {
    pub fn key(&self) -> ToolKey {
        self.key
    }

    pub fn new(
        key: ToolKey,
        frame: DialogFrame,
        plugins: WeakEntity<PluginStore>,
        view: Entity<PluginView>,
        cx: &mut Context<Self>,
    ) -> Self {
        Self {
            key,
            frame,
            plugins,
            view,
            focus_handle: cx.focus_handle(),
            focus_first: true,
            closed: false,
        }
    }

    pub(in crate::ui::dialog) fn dismiss(&mut self, cx: &mut Context<Self>) {
        cx.emit(DismissEvent);
    }

    /// The window took the dialog away — Esc, ×, `ui.hide`, another dialog, Settings closing
    /// under it: the view is out of sight and the plugin hears it (`tool-window-hidden`), once.
    pub fn closed(&mut self, cx: &mut Context<Self>) {
        if std::mem::replace(&mut self.closed, true) {
            return;
        }
        self.view.update(cx, |view, cx| view.set_visible(false, cx));
        let key = self.key;
        self.plugins
            .update(cx, |store, _| store.tool_window_visibility(key, false))
            .ok();
    }

    fn step(&mut self, forward: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.view
            .update(cx, |view, cx| view.focus_field_step(forward, window, cx));
    }
}

impl Focusable for PluginDialog {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for PluginDialog {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.focus_first && self.focus_handle.is_focused(window) && self.view.read(cx).has_view()
        {
            self.focus_first = false;
            let (view, large) = (self.view.clone(), self.frame.is_large());
            cx.defer_in(window, move |_, window, cx| match large {
                // The keys of its lists; a field takes the keyboard when the plugin says so.
                true => window.focus(&view.focus_handle(cx)),
                false => view.update(cx, |view, cx| {
                    view.focus_first_field(window, cx);
                }),
            });
        }
        self.framed(window, cx)
            .key_context(CONTEXT)
            .track_focus(&self.focus_handle)
            .on_action(cx.listener(|this, _: &Dismiss, _, cx| this.dismiss(cx)))
            // Esc and ⇧Esc in the view: what hides a window of the islands closes the dialog.
            .on_action(cx.listener(|this, _: &FocusEditor, _, cx| this.dismiss(cx)))
            .on_action(cx.listener(|this, _: &Hide, _, cx| this.dismiss(cx)))
            .on_action(
                cx.listener(|this, _: &FocusNextField, window, cx| this.step(true, window, cx)),
            )
            .on_action(
                cx.listener(|this, _: &FocusPreviousField, window, cx| {
                    this.step(false, window, cx)
                }),
            )
            .child(match self.frame.is_large() {
                true => gpui::div()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .child(self.view.clone())
                    .into_any_element(),
                false => self.view.clone().into_any_element(),
            })
    }
}
