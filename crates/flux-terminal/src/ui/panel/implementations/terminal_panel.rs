use std::cell::Cell;
use std::path::PathBuf;
use std::rc::Rc;

use gpui::prelude::*;
use gpui::{
    AnyElement, App, ClickEvent, Context, DismissEvent, Div, DragMoveEvent, Entity, EventEmitter,
    FocusHandle, Focusable, Pixels, Point, Render, ScrollHandle, Window, div, px,
};

use crate::actions::{
    CloseOtherTabs, CloseTab, MoveToEditor, NewTerminal, RenameTab, SplitDown, SplitRight,
};
use crate::api::{DraggedTerminal, TerminalGroupEvent, TerminalPanelEvent};
use crate::model::start_failure::StartFailure;
use crate::ui::failure_card::failure_card;
use crate::ui::group::{TerminalGroup, confirm_terminate};
use crate::ui::panel::{Menu, PanelTab, TerminalPanel};
use flux_base::components as ui;
use flux_base::context_menu::ContextMenu;
use flux_base::i18n::tr;
use flux_base::icons::{IconName, icon};
use flux_base::tab_strip::{NextTab, PrevTab, TabStrip};
use flux_base::theme::{self, Theme};

/// How long a new shell gets to start before text is typed into it.
const SHELL_START: std::time::Duration = std::time::Duration::from_millis(700);

impl EventEmitter<TerminalPanelEvent> for TerminalPanel {}

impl TerminalPanel {
    pub fn new(
        root: Option<PathBuf>,
        height: ui::BottomIslandHeight,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let tab_scroll = ScrollHandle::new();
        Self {
            tabs: Vec::new(),
            active: 0,
            root,
            height,
            resizing: false,
            focus_handle: cx.focus_handle(),
            failure: None,
            tab_strip: TabStrip::new(tab_scroll.clone()),
            tab_scroll,
            header_width: Rc::new(Cell::new(f32::INFINITY)),
            drop_index: None,
            menu: None,
        }
    }

    /// A new project root: where new terminals start.
    pub fn set_root(&mut self, root: Option<PathBuf>) {
        self.root = root;
    }

    pub fn is_empty(&self) -> bool {
        self.tabs.is_empty()
    }

    pub fn groups(&self) -> Vec<Entity<TerminalGroup>> {
        self.tabs.iter().map(|tab| tab.group.clone()).collect()
    }

    pub fn active_group(&self) -> Option<Entity<TerminalGroup>> {
        self.tabs.get(self.active).map(|tab| tab.group.clone())
    }

    pub(in crate::ui::panel) fn index_of(&self, group: &Entity<TerminalGroup>) -> Option<usize> {
        self.tabs.iter().position(|tab| tab.group == *group)
    }

    /// ⌘T: a new terminal tab in the project root, focused.
    pub fn new_terminal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.new_terminal_in(self.root.clone(), window, cx);
    }

    /// A new terminal tab in `folder`, focused. If it can't start, a card says why (`false`).
    pub fn new_terminal_in(
        &mut self,
        folder: Option<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        match TerminalGroup::spawn(folder.clone(), self.root.clone(), window, cx) {
            Ok(group) => {
                self.failure = None;
                self.add_group(group, None, window, cx);
                true
            }
            Err(err) => {
                self.failure = Some((StartFailure::of(&err), folder));
                window.focus(&self.focus_handle);
                cx.emit(TerminalPanelEvent::ShellFailed(err.to_string().into()));
                cx.notify();
                false
            }
        }
    }

    /// A new terminal tab with `text` typed at the prompt once the shell has started; `run` also
    /// presses Enter. Claude Code's sign-in runs this way; an install command is only typed, for
    /// the user to read and run.
    pub fn new_terminal_typing(
        &mut self,
        text: String,
        run: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // Not into the terminal in sight when the new one didn't start.
        if !self.new_terminal_in(self.root.clone(), window, cx) {
            return;
        }
        let Some(group) = self.active_group() else {
            return;
        };
        let view = group.read(cx).active_view();
        let mut bytes = text.into_bytes();
        if run {
            bytes.push(b'\r');
        }
        // Typed after the shell's start-up: a profile that reads the terminal (a prompt theme)
        // would take typeahead for itself.
        cx.spawn(async move |_, cx| {
            cx.background_executor().timer(SHELL_START).await;
            view.update(cx, |view, _| view.terminal.input(bytes)).ok();
        })
        .detach();
    }

    /// Adds a tab (a new one, or one moved from the editor area) at `index` (by default, after the
    /// active one) and focuses it.
    pub fn add_group(
        &mut self,
        group: Entity<TerminalGroup>,
        index: Option<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let subscription = cx.subscribe_in(&group, window, Self::on_group_event);
        let index = index
            .unwrap_or(if self.tabs.is_empty() {
                0
            } else {
                self.active + 1
            })
            .min(self.tabs.len());
        self.tabs.insert(
            index,
            PanelTab {
                group,
                _subscription: subscription,
            },
        );
        self.activate(index, window, cx);
    }

    /// Makes a tab the panel's active one (a plugin shows its terminal, part 8.2); `focus` — its
    /// terminal takes the keyboard. `false` if it isn't here.
    pub fn show_group(
        &mut self,
        group: &Entity<TerminalGroup>,
        focus: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(index) = self.index_of(group) else {
            return false;
        };
        if focus {
            self.activate(index, window, cx);
        } else {
            self.active = index;
            self.failure = None;
            self.tab_strip.reveal(index);
            group.update(cx, |group, cx| group.clear_bell(cx));
            cx.notify();
        }
        true
    }

    /// Takes a tab out of the panel without closing its terminals (it moves to the editor area).
    /// `false` if it isn't here.
    pub fn remove_group(&mut self, group: &Entity<TerminalGroup>, cx: &mut Context<Self>) -> bool {
        let Some(index) = self.index_of(group) else {
            return false;
        };
        self.tabs.remove(index);
        if index < self.active || self.active >= self.tabs.len() {
            self.active = self.active.saturating_sub(1);
        }
        cx.notify();
        true
    }

    /// Focuses the active terminal; an empty panel gets a new one.
    pub fn focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.active_group() {
            Some(group) => window.focus(&group.focus_handle(cx)),
            None => self.new_terminal(window, cx),
        }
    }

    /// Whether focus is somewhere in the panel: a terminal, the empty panel, a tab's menu.
    pub fn contains_focus(&self, window: &Window, cx: &App) -> bool {
        self.focus_handle.contains_focused(window, cx)
            || self
                .tabs
                .iter()
                .any(|tab| tab.group.read(cx).contains_focus(window, cx))
            || self
                .menu
                .as_ref()
                .is_some_and(|menu| menu.menu.focus_handle(cx).is_focused(window))
    }

    /// Makes a tab active and moves focus into it; its bell mark goes away.
    pub(in crate::ui::panel) fn activate(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(tab) = self.tabs.get(index) else {
            return;
        };
        let group = tab.group.clone();
        self.active = index;
        self.failure = None;
        // Into view, gliding (`TabStrip::reveal`).
        self.tab_strip.reveal(index);
        group.update(cx, |group, cx| group.clear_bell(cx));
        window.focus(&group.focus_handle(cx));
        cx.notify();
    }

    /// ⌘⇧] / ⌘⇧[ in the panel: the next or the previous tab, around the end.
    fn cycle(&mut self, step: isize, window: &mut Window, cx: &mut Context<Self>) {
        let len = self.tabs.len() as isize;
        if len > 0 {
            let index = (self.active as isize + step).rem_euclid(len);
            self.activate(index as usize, window, cx);
        }
    }

    /// Closes a tab: its terminals end. Asks first if a command runs in it.
    pub(in crate::ui::panel) fn close_tab(
        &mut self,
        group: Entity<TerminalGroup>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let confirm = group.update(cx, |group, cx| group.confirm_close(window, cx));
        cx.spawn_in(window, async move |this, cx| {
            if confirm.await {
                this.update_in(cx, |this, window, cx| this.discard(&group, window, cx))
                    .ok();
            }
        })
        .detach();
    }

    /// Closes every tab but the active one, asking once if commands run in them.
    fn close_other_tabs(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(active) = self.active_group() else {
            return;
        };
        let others: Vec<_> = self.groups().into_iter().filter(|g| *g != active).collect();
        let running: Vec<String> = others
            .iter()
            .flat_map(|group| group.read(cx).running_processes(cx))
            .collect();
        let confirm = confirm_terminate(&running, window, cx);
        cx.spawn_in(window, async move |this, cx| {
            if !confirm.await {
                return;
            }
            this.update_in(cx, |this, window, cx| {
                for group in &others {
                    this.discard(group, window, cx);
                }
            })
            .ok();
        })
        .detach();
    }

    /// Drops a tab whose terminals are done (closed, or the last pane's shell exited). Focus goes
    /// to the new active tab if it was in the dropped one; the last tab gone empties the panel.
    fn discard(
        &mut self,
        group: &Entity<TerminalGroup>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let had_focus = self.focus_handle.contains_focused(window, cx)
            || group.read(cx).contains_focus(window, cx);
        if !self.remove_group(group, cx) {
            return;
        }
        if self.tabs.is_empty() {
            return cx.emit(TerminalPanelEvent::Empty);
        }
        if had_focus {
            self.activate(self.active, window, cx);
        }
    }

    fn on_group_event(
        &mut self,
        group: &Entity<TerminalGroup>,
        event: &TerminalGroupEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            TerminalGroupEvent::TitleChanged | TerminalGroupEvent::Bell => cx.notify(),
            TerminalGroupEvent::OpenLink(link) => {
                cx.emit(TerminalPanelEvent::OpenLink(link.clone()))
            }
            TerminalGroupEvent::Empty => self.discard(group, window, cx),
            TerminalGroupEvent::ShellFailed(reason) => {
                cx.emit(TerminalPanelEvent::ShellFailed(reason.clone()))
            }
        }
    }

    // --- Tab menu ---

    /// Right-click on a tab: it becomes active and focused (the menu's commands go to it), then
    /// the menu opens at the cursor.
    pub(in crate::ui::panel) fn secondary_click(
        &mut self,
        index: usize,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.activate(index, window, cx);
        let several = self.tabs.len() > 1;
        let menu = cx.new(|cx| {
            ContextMenu::new(window, cx)
                .entry(tr("Rename…"), RenameTab)
                .icon(IconName::Pencil)
                .entry(tr("Move to Editor"), MoveToEditor)
                .icon(IconName::LayoutEditor)
                .separator()
                .entry(tr("New Terminal"), NewTerminal)
                .icon(IconName::Plus)
                .entry(tr("Split Right"), SplitRight)
                .icon(IconName::SplitRight)
                .entry(tr("Split Down"), SplitDown)
                .icon(IconName::SplitDown)
                .separator()
                .entry(tr("Close Tab"), CloseTab)
                .icon(IconName::Close)
                .entry_if(several, tr("Close Other Tabs"), CloseOtherTabs)
        });
        let focus = menu.focus_handle(cx);
        let subscriptions = [
            cx.subscribe_in(&menu, window, |this, menu, _: &DismissEvent, window, cx| {
                this.close_menu(menu, window, cx)
            }),
            cx.on_focus_out(&focus, window, {
                let menu = menu.clone();
                move |this, _, window, cx| this.close_menu(&menu, window, cx)
            }),
        ];
        window.focus(&focus);
        self.menu = Some(Menu {
            menu,
            position,
            _subscriptions: subscriptions,
        });
        cx.notify();
    }

    /// Closes the menu (if it is still the same one); Esc in the menu returns focus to the tab.
    fn close_menu(
        &mut self,
        menu: &Entity<ContextMenu>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.menu.as_ref().is_none_or(|open| open.menu != *menu) {
            return;
        }
        let had_focus = menu.focus_handle(cx).contains_focused(window, cx);
        self.menu = None;
        if had_focus && let Some(group) = self.active_group() {
            window.focus(&group.focus_handle(cx));
        }
        cx.notify();
    }

    // --- Dragging tabs ---

    /// A terminal tab is dragged over the pill at `index`: it would land before it, or after it in
    /// the pill's right half.
    pub(in crate::ui::panel) fn drag_over_tab(
        &mut self,
        index: usize,
        event: &DragMoveEvent<DraggedTerminal>,
        cx: &mut Context<Self>,
    ) {
        let position = event.event.position;
        if !event.bounds.contains(&position) {
            return;
        }
        let after = position.x > event.bounds.center().x;
        self.set_drop_index(Some(index + usize::from(after)), cx);
    }

    /// Outside the header: nowhere.
    pub(in crate::ui::panel) fn drag_over_header(
        &mut self,
        event: &DragMoveEvent<DraggedTerminal>,
        cx: &mut Context<Self>,
    ) {
        if !event.bounds.contains(&event.event.position) {
            self.set_drop_index(None, cx);
        }
    }

    /// Over the free space after the pills: at the end.
    pub(in crate::ui::panel) fn drag_over_tail(
        &mut self,
        event: &DragMoveEvent<DraggedTerminal>,
        cx: &mut Context<Self>,
    ) {
        if event.bounds.contains(&event.event.position) {
            self.set_drop_index(Some(self.tabs.len()), cx);
        }
    }

    fn set_drop_index(&mut self, index: Option<usize>, cx: &mut Context<Self>) {
        if self.drop_index != index {
            self.drop_index = index;
            cx.notify();
        }
    }

    /// A terminal tab dropped on the strip: one of ours moves to its new place; one from the editor
    /// area is handed over by the window ([`TerminalPanelEvent::MoveToPanel`]).
    pub(in crate::ui::panel) fn drop_tab(
        &mut self,
        dragged: &DraggedTerminal,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let index = self.drop_index.take().unwrap_or(self.tabs.len());
        // The tabs are at once where the drop put them.
        self.tab_strip.settle();
        cx.notify();
        let group = dragged.group.clone();
        let Some(from) = self.index_of(&group) else {
            return cx.emit(TerminalPanelEvent::MoveToPanel { group, index });
        };
        // Taking the tab out shifts the places after it by one.
        let to = if from < index { index - 1 } else { index };
        if to == from {
            return self.activate(from, window, cx);
        }
        let tab = self.tabs.remove(from);
        self.tabs.insert(to, tab);
        self.activate(to, window, cx);
    }

    // --- Display ---

    /// What is under the header: the card of a terminal that didn't start, the terminals of the active tab, or a way to
    /// open one.
    fn render_body(&self, cx: &mut Context<Self>) -> AnyElement {
        let ui = Theme::ui(cx);
        let body = div().flex_1().min_h_0();
        // Without a terminal in focus its keys (a new one, hide the panel) still work.
        let empty = |body: Div| body.key_context("Terminal");
        if let Some((failure, _)) = &self.failure {
            let retry = cx.listener(|this, _: &ClickEvent, window, cx| {
                let folder = this.failure.as_ref().and_then(|(_, folder)| folder.clone());
                this.new_terminal_in(folder, window, cx);
            });
            let close = (!self.tabs.is_empty()).then(|| {
                cx.listener(|this, _: &ClickEvent, window, cx| {
                    this.activate(this.active, window, cx)
                })
            });
            return empty(body)
                .child(failure_card(failure, ui, retry, close))
                .into_any_element();
        }
        if let Some(group) = self.active_group() {
            return body.child(group).into_any_element();
        }
        let keys = ui::shortcut_for(&NewTerminal, cx);
        let button = ui::primary_button("terminal-open", tr("New Terminal"), true, ui)
            .tooltip(ui::tooltip(tr("New Terminal"), keys))
            .on_click(
                cx.listener(|this, _: &ClickEvent, window, cx| this.new_terminal(window, cx)),
            );
        empty(body)
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(10.))
            .child(icon(IconName::Terminal, ui.dim).size(px(24.)))
            .child(
                div()
                    .text_size(px(13.))
                    .text_color(ui.text_muted)
                    .child(tr("No terminals")),
            )
            .child(button)
            .into_any_element()
    }
}

impl Focusable for TerminalPanel {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        match self.active_group() {
            Some(group) => group.focus_handle(cx),
            None => self.focus_handle.clone(),
        }
    }
}

impl Render for TerminalPanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ui = Theme::ui(cx);
        self.resizing &= cx.has_active_drag();
        // The window may have shrunk since the height was set.
        let max_height =
            f32::from(window.viewport_size().height) * ui::BottomIslandHeight::MAX_SHARE;
        let height = self.height.get_within(max_height);
        let body = self.render_body(cx);
        div()
            .track_focus(&self.focus_handle)
            .relative()
            // The island's width: as a cached view (`Workspace::render_bottom_tool`) it is
            // laid out on its own.
            .w_full()
            .h(px(height))
            .flex()
            .flex_col()
            .font_family(theme::ui_font())
            .text_size(px(theme::TEXT_SM))
            .on_action(cx.listener(|this, _: &NextTab, window, cx| this.cycle(1, window, cx)))
            .on_action(cx.listener(|this, _: &PrevTab, window, cx| this.cycle(-1, window, cx)))
            .on_action(cx.listener(|this, _: &CloseTab, window, cx| {
                if let Some(group) = this.active_group() {
                    this.close_tab(group, window, cx)
                }
            }))
            .on_action(cx.listener(|this, _: &RenameTab, _, cx| {
                if let Some(group) = this.active_group() {
                    cx.emit(TerminalPanelEvent::Rename(group));
                }
            }))
            .on_action(
                cx.listener(|this, _: &CloseOtherTabs, window, cx| {
                    this.close_other_tabs(window, cx)
                }),
            )
            .on_drag_move(cx.listener(
                move |this, event: &DragMoveEvent<ui::DraggedBottomIslandEdge>, _, cx| {
                    // The handle sits in the gap above the edge: the edge follows the mouse
                    // without jumping.
                    let height = f32::from(event.bounds.bottom() - event.event.position.y)
                        - ui::resize_handle_center(ui::style(cx));
                    this.height.set_within(height, max_height);
                    this.resizing = true;
                    cx.notify();
                },
            ))
            .child(self.render_header(window, cx))
            .child(body)
            .child(ui::bottom_island_resize_handle(
                "terminal-panel-resize",
                self.resizing,
                ui::resize_handle_center(ui::style(cx)),
                ui,
            ))
            .child(ContextMenu::slot(
                "terminal-panel-menu",
                self.menu.as_ref().map(|menu| (&menu.menu, menu.position)),
            ))
    }
}
