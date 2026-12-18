//! What a row of «My automations» offers besides selecting it: the trash on the row under the mouse
//! and on the selected one, the menu of the right button (Turn On / Turn Off, Delete…) and ⌘⌫ for
//! the selected automation. Deleting asks first, in one calm question. The canvas menus of blocks
//! and groups (`groups.rs`) open in the same slot.

use flux_flow::FlowId;
use gpui::{
    AnyElement, AppContext as _, Context, DismissEvent, Div, Entity, Focusable, Pixels, Point,
    Stateful, Subscription, Window, actions, prelude::*,
};

use super::editor::FlowsView;
use crate::base::context_menu::ContextMenu;
use crate::base::dialog::Dialog;
use crate::i18n::{tr, trf};

actions!(
    flows,
    [
        /// ⌘⌫ (Windows: Ctrl+Backspace): deletes the selected automation, after a question.
        DeleteFlow,
        /// The list's menu: turns the selected automation on or off.
        ToggleFlowEnabled,
    ]
);

/// The menu of the right button over a row of the list.
pub(super) struct ListMenu {
    pub(super) menu: Entity<ContextMenu>,
    pub(super) position: Point<Pixels>,
    _subscriptions: [Subscription; 2],
}

impl FlowsView {
    /// The right button on a row: the automation is selected and its menu opens at the pointer.
    pub(super) fn open_list_menu(
        &mut self,
        flow_id: FlowId,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(enabled) = self.flow_enabled(&flow_id, cx) else {
            return;
        };
        self.select_flow(flow_id, cx);
        // The items go to whoever had the keyboard before the menu: the view itself.
        window.focus(&self.focus_handle);
        let menu = cx.new(|cx| {
            ContextMenu::new(window, cx)
                .entry(
                    if enabled {
                        tr("Turn off")
                    } else {
                        tr("Turn on")
                    },
                    ToggleFlowEnabled,
                )
                .separator()
                .entry(tr("Delete…"), DeleteFlow)
        });
        self.show_canvas_menu(menu, position, window, cx);
    }

    /// Shows `menu` at `position` in the view's one menu slot (rows of the list, the canvas).
    pub(super) fn show_canvas_menu(
        &mut self,
        menu: Entity<ContextMenu>,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let focus = menu.focus_handle(cx);
        let subscriptions = [
            cx.subscribe_in(&menu, window, |this, menu, _: &DismissEvent, window, cx| {
                this.close_list_menu(menu, window, cx)
            }),
            cx.on_focus_out(&focus, window, {
                let menu = menu.clone();
                move |this, _, window, cx| this.close_list_menu(&menu, window, cx)
            }),
        ];
        window.focus(&focus);
        self.list_menu = Some(ListMenu {
            menu,
            position,
            _subscriptions: subscriptions,
        });
        cx.notify();
    }

    /// Closes the menu (if it is still the same one); Esc in it returns the keyboard to the view.
    fn close_list_menu(
        &mut self,
        menu: &Entity<ContextMenu>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self
            .list_menu
            .as_ref()
            .is_none_or(|open| open.menu != *menu)
        {
            return;
        }
        let had_focus = menu.focus_handle(cx).contains_focused(window, cx);
        self.list_menu = None;
        if had_focus {
            window.focus(&self.focus_handle);
        }
        cx.notify();
    }

    /// Whether the automation is on; `None` — there is no such automation.
    fn flow_enabled(&self, flow_id: &FlowId, cx: &Context<Self>) -> Option<bool> {
        let model = self.model(cx)?;
        model
            .read(cx)
            .snapshot()
            .flows
            .iter()
            .find(|flow| &flow.id == flow_id)
            .map(|flow| flow.enabled)
    }

    fn toggle_selected_flow_enabled(&mut self, cx: &mut Context<Self>) {
        let Some(flow_id) = self.selected_flow.clone() else {
            return;
        };
        let (Some(model), Some(enabled)) = (self.model(cx), self.flow_enabled(&flow_id, cx)) else {
            return;
        };
        model.update(cx, |model, cx| {
            model.set_flow_enabled(flow_id, !enabled, cx)
        });
    }

    /// Deletes an automation after a question; with the selected one its inspector closes.
    pub(super) fn request_delete_flow(
        &mut self,
        flow_id: FlowId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(model) = self.model(cx) else {
            return;
        };
        let flow_name = model
            .read(cx)
            .snapshot()
            .flows
            .iter()
            .find(|flow| flow.id == flow_id)
            .map_or_else(|| flow_id.0.clone(), |flow| flow.name.clone());
        let answer = Dialog::warning(trf("Delete flow “{0}”?", &[&flow_name]))
            .message(tr("Its queued events will be deleted too."))
            .danger(tr("Delete"))
            .cancel(tr("Cancel"))
            .show(window, cx);
        cx.spawn(async move |this, cx| {
            if answer.await == Some(0) {
                let _ = this.update(cx, |this, cx| {
                    if this.selected_flow.as_ref() == Some(&flow_id) {
                        this.inspector_open = false;
                        this.selected_node = None;
                    }
                    this.undo_histories.remove(&flow_id);
                    if let Some(model) = this.model(cx) {
                        model.update(cx, |model, cx| model.delete_flow(flow_id, cx));
                    }
                });
            }
        })
        .detach();
    }

    /// The list's actions on the view's root: ⌘⌫ and the menu's items.
    pub(super) fn list_actions(root: Stateful<Div>, cx: &mut Context<Self>) -> Stateful<Div> {
        root.on_action(cx.listener(|this, _: &DeleteFlow, window, cx| {
            if !this.is_any_text_input_focused(window, cx) {
                this.request_delete_selected(window, cx);
            }
        }))
        .on_action(
            cx.listener(|this, _: &ToggleFlowEnabled, _, cx| this.toggle_selected_flow_enabled(cx)),
        )
    }

    /// The menu over the view, drawn in every frame, open or not: it fades out once closed.
    pub(super) fn render_list_menu(&self) -> AnyElement {
        ContextMenu::slot(
            "flows-list-menu",
            self.list_menu
                .as_ref()
                .map(|open| (&open.menu, open.position)),
        )
    }
}
