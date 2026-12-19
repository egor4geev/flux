use gpui::prelude::*;
use gpui::{
    App, ClickEvent, Context, DismissEvent, Entity, EventEmitter, FocusHandle, Focusable,
    FontWeight, Render, WeakEntity, Window, div, px, relative,
};

use crate::base::components as ui;
use crate::base::icons::IconName;
use crate::base::theme::{self, Theme};
use crate::frame::notifications_panel::{FocusEditor, Hide};
use crate::i18n::tr;
use crate::plugins::ui::dialog::{CONTEXT, Dismiss, PluginDialog};
use crate::plugins::view::{FocusNextField, FocusPreviousField, PluginView};
use crate::plugins::{PluginStore, ToolKey};

/// The dialog's width.
const WIDTH: f32 = 440.;

/// The share of the window's height the dialog grows to; then its content scrolls.
const MAX_SHARE: f32 = 0.85;

impl EventEmitter<DismissEvent> for PluginDialog {}

impl PluginDialog {
    pub(in crate::plugins::ui::dialog) fn new(
        key: ToolKey,
        plugins: WeakEntity<PluginStore>,
        view: Entity<PluginView>,
        cx: &mut Context<Self>,
    ) -> Self {
        Self {
            key,
            plugins,
            view,
            focus_handle: cx.focus_handle(),
            focus_first: true,
            closed: false,
        }
    }

    fn dismiss(&mut self, cx: &mut Context<Self>) {
        cx.emit(DismissEvent);
    }

    /// The window took the dialog away — Esc, ×, `ui.hide`, another dialog, Settings closing
    /// under it: the view is out of sight and the plugin hears it (`tool-window-hidden`), once.
    pub(crate) fn closed(&mut self, cx: &mut Context<Self>) {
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
        let ui = Theme::ui(cx);
        if self.focus_first && self.focus_handle.is_focused(window) && self.view.read(cx).has_view()
        {
            self.focus_first = false;
            let view = self.view.clone();
            cx.defer_in(window, move |_, window, cx| {
                view.update(cx, |view, cx| view.focus_first_field(window, cx));
            });
        }
        let title = self.view.read(cx).title();
        let height = f32::from(window.viewport_size().height) * MAX_SHARE;
        let max_height = ui::dialog_height(height, window);
        ui::popover(ui)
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
            .w(px(WIDTH))
            .max_w(relative(0.9))
            .max_h(px(max_height))
            // A gallery (a profile's media) scrolls by itself in the height a dialog may have.
            .when(self.view.read(cx).fills_dialog(), |dialog| {
                dialog.h(px(max_height))
            })
            .flex()
            .flex_col()
            // Clicks on the dialog stay on it.
            .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap_2()
                    .pl_5()
                    .pr_3()
                    .pt_4()
                    .pb_3()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_size(px(theme::TEXT_LG))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(title),
                    )
                    .child(
                        ui::icon_button("plugin-dialog-close", IconName::Close, ui)
                            .tooltip(ui::tooltip(tr("Close"), None))
                            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.dismiss(cx))),
                    ),
            )
            .child(self.view.clone())
    }
}
