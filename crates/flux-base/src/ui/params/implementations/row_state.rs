use std::cell::Cell;
use std::rc::Rc;

use gpui::prelude::*;
use gpui::{Context, DismissEvent, Entity, Focusable as _, Window};

use crate::context_menu::ContextMenu;
use crate::ui::params::RowState;

impl RowState {
    pub(in crate::ui::params) fn new(cx: &mut Context<Self>) -> Self {
        Self {
            focus: cx.focus_handle().tab_index(0).tab_stop(true),
            segments: Rc::default(),
            button: Rc::new(Cell::default()),
            closing: false,
            menu: None,
        }
    }

    /// Opens the menu made by `build` under the button, or closes the open one. Its items go to the
    /// button: the menu gives the focus back to it.
    pub(in crate::ui::params) fn toggle_menu(
        &mut self,
        build: impl FnOnce(ContextMenu) -> ContextMenu,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let closing = std::mem::take(&mut self.closing);
        if self.menu.take().is_none() && !closing {
            window.focus(&self.focus);
            let menu = cx.new(|cx| build(ContextMenu::new(window, cx)));
            window.focus(&menu.read(cx).focus_handle(cx));
            let closed = cx.subscribe(&menu, |this: &mut Self, _, _: &DismissEvent, cx| {
                this.menu = None;
                cx.notify();
            });
            self.menu = Some((menu, closed));
        }
        cx.notify();
    }

    pub(in crate::ui::params) fn open_menu(&self) -> Option<&Entity<ContextMenu>> {
        self.menu.as_ref().map(|(menu, _)| menu)
    }
}
