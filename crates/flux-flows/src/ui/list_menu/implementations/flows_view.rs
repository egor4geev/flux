use flux_flow::FlowId;
use gpui::prelude::*;
use gpui::{
    AnyElement, Context, DismissEvent, Div, Entity, Focusable, MouseButton, Pixels, Point,
    Stateful, Window, actions, div,
};

use crate::ui::editor::FlowsView;
use crate::ui::list_menu::ListMenu;
use flux_base::context_menu::ContextMenu;
use flux_base::dialog::Dialog;
use flux_base::i18n::{tr, trf};
use flux_base::icons::IconName;
use flux_base::input_dialog::InputDialog;
use flux_base::theme::UiColors;

actions!(
    flows,
    [
        /// ⌘⌫ (Windows: Ctrl+Backspace): deletes the selected automation, after a question.
        DeleteFlow,
        /// The list's menu: turns the selected automation on or off.
        ToggleFlowEnabled,
        /// The list's menu: a new name for the selected automation.
        RenameFlow,
        /// The list's menu: a copy of the selected automation, turned off.
        DuplicateFlow,
    ]
);

impl FlowsView {
    /// The right button on a row: the automation is selected and its menu opens at the pointer.
    pub(in crate::ui) fn open_list_menu(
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
        let (label, glyph) = if enabled {
            (tr("Turn off"), IconName::Stop)
        } else {
            (tr("Turn on"), IconName::Play)
        };
        let menu = cx.new(|cx| {
            ContextMenu::new(window, cx)
                .entry(label, ToggleFlowEnabled)
                .icon(glyph)
                .entry(tr("Rename…"), RenameFlow)
                .icon(IconName::Pencil)
                .entry(tr("Duplicate"), DuplicateFlow)
                .icon(IconName::Copy)
                .separator()
                .entry(tr("Delete…"), DeleteFlow)
                .icon(IconName::Trash)
                .danger()
        });
        self.show_canvas_menu(menu, position, window, cx);
    }

    /// Shows `menu` at `position` in the view's one menu slot (rows of the list, the canvas).
    pub(in crate::ui) fn show_canvas_menu(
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
        if let Some(enabled) = self.flow_enabled(&flow_id, cx) {
            self.set_flow_on(&flow_id, !enabled, cx);
        }
    }

    /// Asks for a new name of the selected automation.
    fn request_rename_flow(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(flow) = self.current_flow(cx) else {
            return;
        };
        let view = cx.entity().downgrade();
        let dialog = cx.new(|cx| {
            InputDialog::new(
                IconName::Pencil,
                tr("Rename the flow"),
                tr("Name"),
                window,
                cx,
            )
            .text(&flow.name, cx)
            .confirm_label(tr("Rename"))
            .validate(
                |name, _, _| {
                    if name.trim().is_empty() {
                        Err(tr("The name can't be empty").into())
                    } else {
                        Ok(())
                    }
                },
                cx,
            )
            .on_confirm(move |name, _, _, cx| {
                let _ = view.update(cx, |this, cx| {
                    this.rename_flow(&flow.id, name.trim().to_string(), cx)
                });
            })
        });
        let closed = cx.subscribe_in(&dialog, window, |this, _, _: &DismissEvent, window, cx| {
            this.rename_dialog = None;
            window.focus(&this.focus_handle);
            cx.notify();
        });
        window.focus(&dialog.focus_handle(cx));
        self.rename_dialog = Some((dialog, closed));
        cx.notify();
    }

    /// The open question for a name, over the whole window.
    pub(in crate::ui) fn render_rename_dialog(
        &self,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let (dialog, _) = self.rename_dialog.as_ref()?;
        Some(
            div()
                .occlude()
                .absolute()
                .inset_0()
                .flex()
                .items_center()
                .justify_center()
                .bg(UiColors::tint(ui.shadow, 0.30))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, window, cx| {
                        this.rename_dialog = None;
                        window.focus(&this.focus_handle);
                        cx.notify();
                    }),
                )
                .child(
                    div()
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .child(dialog.clone()),
                )
                .into_any_element(),
        )
    }

    fn duplicate_selected_flow(&mut self, cx: &mut Context<Self>) {
        if let Some(flow_id) = self.selected_flow.clone() {
            self.duplicate_flow(&flow_id, cx);
        }
    }

    /// Deletes an automation after a question; with the selected one its inspector closes.
    pub(in crate::ui) fn request_delete_flow(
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
    pub(in crate::ui) fn list_actions(
        root: Stateful<Div>,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        root.on_action(cx.listener(|this, _: &DeleteFlow, window, cx| {
            if !this.is_any_text_input_focused(window, cx) {
                this.request_delete_selected(window, cx);
            }
        }))
        .on_action(
            cx.listener(|this, _: &ToggleFlowEnabled, _, cx| this.toggle_selected_flow_enabled(cx)),
        )
        .on_action(
            cx.listener(|this, _: &RenameFlow, window, cx| this.request_rename_flow(window, cx)),
        )
        .on_action(cx.listener(|this, _: &DuplicateFlow, _, cx| this.duplicate_selected_flow(cx)))
    }

    /// The menu over the view, drawn in every frame, open or not: it fades out once closed.
    pub(in crate::ui) fn render_list_menu(&self) -> AnyElement {
        ContextMenu::slot(
            "flows-list-menu",
            self.list_menu
                .as_ref()
                .map(|open| (&open.menu, open.position)),
        )
    }
}
