use gpui::{
    App, Context, Div, Entity, Focusable, MouseButton, Stateful, Subscription, Window, div,
    prelude::*, px, relative,
};

use super::{LeftTool, RightTool, TabItem, Workspace};
use crate::base::notification_center::NotificationCenter;
use crate::base::theme::UiColors;
use crate::frame::notifications_panel::NotificationsPanel;
use crate::plugins::{PluginStore, PluginStoreEvent, ToolKey};
use crate::{base::components as ui, frame::notifications_panel};

/// The width of the notifications at the bell.
const JOURNAL_WIDTH: f32 = 390.;

impl Workspace {
    /// The tab of a plugin's window in the editor.
    pub(super) fn index_of_plugin_tab(&self, key: ToolKey) -> Option<usize> {
        self.tabs
            .iter()
            .position(|tab| tab.item.plugin_tool() == Some(key))
    }

    /// Opens a plugin's window that lives in the editor as a tab after the active one, or brings
    /// its tab forward; the plugin hears `tool-window-shown` when it opens.
    fn show_plugin_tab(&mut self, key: ToolKey, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(index) = self.index_of_plugin_tab(key) {
            return self.activate(index, window, cx);
        }
        let Some(view) = self.plugin_tool_view(key, cx) else {
            return;
        };
        self.insert_tab(TabItem::Plugin(key, view), Vec::new(), None, window, cx);
        self.plugins
            .update(cx, |store, _| store.tool_window_visibility(key, true));
    }

    /// Closes a plugin window's tab (`ui.hide`); the plugin hears `tool-window-hidden`.
    pub(super) fn hide_plugin_tab(
        &mut self,
        key: ToolKey,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(index) = self.index_of_plugin_tab(key) {
            self.remove_tab_at(index, window, cx);
        }
    }

    /// Whether a plugin's tool window lives among the editor's tabs.
    fn plugin_tool_in_editor(&self, key: ToolKey, cx: &App) -> bool {
        self.plugins
            .read(cx)
            .tool_window(key)
            .is_some_and(|tool| tool.in_editor())
    }

    // --- The island on the right ---

    /// The launchpad, the bell, the palette: shows the window focused, or hides it (with no shortcut,
    /// it is reached by the mouse — a second click hides, whatever has the focus).
    pub(super) fn toggle_notifications(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.journal_open {
            self.close_journal(window, cx);
        } else {
            self.open_journal(window, cx);
        }
    }

    /// The journal of notifications floats on the right over everything, Automations too, like
    /// the system's notification center: the layout stays as it is.
    pub(super) fn open_journal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.journal_open = true;
        self.notification_center
            .update(cx, |center, cx| center.set_journal_in_sight(true, cx));
        self.notifications_panel
            .update(cx, |panel, cx| panel.set_visible(true, cx));
        window.focus(&self.notifications_panel.focus_handle(cx));
        cx.notify();
    }

    /// The bell, Esc, a click beside the journal: it goes, and the focus, if it was there, goes
    /// back.
    pub(super) fn close_journal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.journal_open {
            return;
        }
        self.journal_open = false;
        self.notification_center
            .update(cx, |center, cx| center.set_journal_in_sight(false, cx));
        let focused = self.notifications_panel.read(cx).contains_focus(window, cx);
        self.notifications_panel
            .update(cx, |panel, cx| panel.set_visible(false, cx));
        if focused || window.focused(cx).is_none() {
            self.focus_active(window, cx);
        }
        cx.notify();
    }

    /// A plugin's tool window: its launchpad icon, its keys, the palette — shows it focused, or
    /// hides it. A window in the editor opens as a tab, or its tab comes forward.
    pub(crate) fn toggle_plugin_tool(
        &mut self,
        key: ToolKey,
        restore_previous: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let store = self.plugins.read(cx);
        // A window with tabs is opened by its plugin only.
        let Some(tool) = store.tool_window(key).filter(|tool| tool.openable()) else {
            return;
        };
        let (left, large) = (tool.on_left(), tool.is_large());
        // A large window (API 0.12) is over everything, Automations too.
        if large {
            return super::plugin_dialog::toggle(self, key, window, cx);
        }
        // Behind Automations: the window comes into sight as it was, not hidden by the toggle.
        if self.uncover(window, cx) && self.plugin_tool_open(key, cx) {
            if let Some(view) = self.plugin_tool_view(key, cx) {
                window.focus(&view.focus_handle(cx));
            }
            return;
        }
        if left {
            return if self.left_tool() == Some(LeftTool::Plugin(key)) {
                if !restore_previous {
                    self.left.forget_before_plugin();
                }
                self.hide_left_plugin(window, cx)
            } else {
                self.show_left_plugin(key, true, window, cx)
            };
        }
        if self.plugin_tool_in_editor(key, cx) {
            return self.show_plugin_tab(key, window, cx);
        }
        if self.right_tool == Some(RightTool::Plugin(key)) {
            return self.hide_right(window, cx);
        }
        self.show_right(RightTool::Plugin(key), window, cx);
    }

    /// Whether a plugin's tool window is shown: its launchpad icon is highlighted (not while it is
    /// covered).
    pub(crate) fn plugin_tool_open(&self, key: ToolKey, cx: &App) -> bool {
        let in_island = self.right_tool == Some(RightTool::Plugin(key))
            || self.left_tool() == Some(LeftTool::Plugin(key));
        (in_island && !self.covered()) || super::plugin_dialog::is_open(self, key, cx)
    }

    /// Whether a plugin's tool window is over the app: a dialog (API 0.5), a large window (0.12).
    fn plugin_tool_over_the_app(&self, key: ToolKey, cx: &App) -> bool {
        self.plugins
            .read(cx)
            .tool_window(key)
            .is_some_and(|tool| tool.over_the_app())
    }

    /// Whether a plugin's tool window lives in the island on the left (API 0.5).
    fn plugin_tool_on_left(&self, key: ToolKey, cx: &App) -> bool {
        self.plugins
            .read(cx)
            .tool_window(key)
            .is_some_and(|tool| tool.on_left())
    }

    /// `ui.open-tab` (API 0.5): the tab opens or comes forward; without `focus` the keyboard stays
    /// where it is (the list the tab was opened from).
    fn open_plugin_tab(
        &mut self,
        key: ToolKey,
        focus: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let keep = if focus { None } else { window.focused(cx) };
        self.show_plugin_tab(key, window, cx);
        if let Some(handle) = keep {
            window.focus(&handle);
        }
    }

    pub(super) fn plugin_tool_view(
        &self,
        key: ToolKey,
        cx: &App,
    ) -> Option<Entity<crate::plugins::view::PluginView>> {
        self.plugins
            .read(cx)
            .tool_window(key)
            .map(|tool| tool.view.clone())
    }

    /// Plugins came, went or turned off: what the window shows of theirs goes with them.
    fn plugins_changed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // A plugin that went away takes its tool window with it.
        if let Some(RightTool::Plugin(key)) = self.right_tool
            && self.plugin_tool_view(key, cx).is_none()
        {
            self.right_tool = None;
            self.focus_active(window, cx);
        }
        if let Some(key) = self.left.plugin()
            && self.plugin_tool_view(key, cx).is_none()
        {
            self.hide_left_plugin(window, cx);
        }
        // And its dialog (API 0.5), its large window (API 0.12).
        for key in super::plugin_dialog::shown(self, cx) {
            if self.plugin_tool_view(key, cx).is_none() {
                super::plugin_dialog::hide(self, key, window, cx);
            }
        }
        // The window the project's state had on the left, once the plugins are found.
        if self.plugins.read(cx).scanned()
            && let Some((plugin, id)) = self.left.take_pending_plugin()
            && self.left_tool().is_none()
        {
            let key = self
                .plugins
                .read(cx)
                .tool_windows()
                .iter()
                .find(|tool| tool.plugin == plugin && tool.id == id && tool.on_left())
                .map(|tool| tool.key);
            // Hiding it brings the tree; a window that is gone leaves the tree.
            self.left.set_tree(self.file_tree.is_some());
            if let Some(key) = key {
                self.show_left_plugin(key, false, window, cx);
            }
        }
        // And its tabs in the editor (turned off, uninstalled, a window gone from the
        // manifest of a plugin under development).
        let gone: Vec<ToolKey> = self
            .tabs
            .iter()
            .filter_map(|tab| tab.item.plugin_tool())
            .filter(|key| self.plugin_tool_view(*key, cx).is_none())
            .collect();
        for key in gone {
            self.hide_plugin_tab(key, window, cx);
        }
        cx.notify();
    }

    /// What the plugins hub tells the window.
    pub(super) fn on_plugin_store_event(
        &mut self,
        _: &Entity<PluginStore>,
        event: &PluginStoreEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            PluginStoreEvent::Changed => self.plugins_changed(window, cx),
            // A dialog (API 0.5), a large window (0.12): over everything.
            PluginStoreEvent::ShowToolWindow(key) if self.plugin_tool_over_the_app(*key, cx) => {
                super::plugin_dialog::show(self, *key, window, cx)
            }
            PluginStoreEvent::HideToolWindow(key) if self.plugin_tool_over_the_app(*key, cx) => {
                super::plugin_dialog::hide(self, *key, window, cx)
            }
            PluginStoreEvent::ShowToolWindow(key) if self.plugin_tool_on_left(*key, cx) => {
                if self.left_tool() != Some(LeftTool::Plugin(*key)) {
                    self.show_left_plugin(*key, true, window, cx);
                }
            }
            PluginStoreEvent::HideToolWindow(key) if self.plugin_tool_on_left(*key, cx) => {
                if self.left.plugin() == Some(*key) {
                    self.hide_left_plugin(window, cx);
                }
            }
            PluginStoreEvent::OpenTab { key, focus } => {
                self.open_plugin_tab(*key, *focus, window, cx)
            }
            PluginStoreEvent::ShowToolWindow(key) => {
                if self.plugin_tool_in_editor(*key, cx) {
                    self.show_plugin_tab(*key, window, cx);
                } else if self.right_tool != Some(RightTool::Plugin(*key)) {
                    self.show_right(RightTool::Plugin(*key), window, cx);
                }
            }
            PluginStoreEvent::HideToolWindow(key) => {
                if self.plugin_tool_in_editor(*key, cx) {
                    self.hide_plugin_tab(*key, window, cx);
                } else if self.right_tool == Some(RightTool::Plugin(*key)) {
                    self.hide_right(window, cx);
                }
            }
            PluginStoreEvent::ProblemsChanged(paths) => self.closed_files_checked(paths, cx),
            PluginStoreEvent::Call { plugin, call } => {
                super::plugin_requests::handle_call(self, plugin, call, window, cx)
            }
            PluginStoreEvent::PluginStopped(plugin) => {
                super::plugin_picker::plugin_stopped(self, plugin, window, cx);
                super::plugin_terminals::plugin_stopped(self, plugin, cx);
                super::plugin_review::plugin_stopped(self, plugin, window, cx);
                crate::base::links::forget(self.plugins.entity_id(), plugin, cx);
            }
        }
    }

    fn show_right(&mut self, tool: RightTool, window: &mut Window, cx: &mut Context<Self>) {
        self.uncover(window, cx);
        // One window at a time in the island: the one shown before goes.
        if self.right_tool.is_some_and(|shown| shown != tool) {
            self.hide_right(window, cx);
        }
        self.right_tool = Some(tool);
        match tool {
            RightTool::Plugin(key) => {
                let Some(view) = self.plugin_tool_view(key, cx) else {
                    self.right_tool = None;
                    return;
                };
                view.update(cx, |view, cx| view.set_visible(true, cx));
                window.focus(&view.focus_handle(cx));
                self.plugins
                    .update(cx, |store, _| store.tool_window_visibility(key, true));
            }
        }
        cx.notify();
    }

    /// ⇧Esc in the window, its hide button, a second click: the island goes, and the focus, if it
    /// was there, goes to the editor.
    pub(super) fn hide_right(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tool) = self.right_tool.take() else {
            return;
        };
        let focused = match tool {
            RightTool::Plugin(key) => {
                self.plugins
                    .update(cx, |store, _| store.tool_window_visibility(key, false));
                match self.plugin_tool_view(key, cx) {
                    Some(view) => {
                        let focused = view.read(cx).contains_focus(window, cx);
                        view.update(cx, |view, cx| view.set_visible(false, cx));
                        focused
                    }
                    None => false,
                }
            }
        };
        if focused || window.focused(cx).is_none() {
            self.focus_active(window, cx);
        }
        cx.notify();
    }

    /// The notifications at the bell of the status bar, over everything; a click beside them hides
    /// them.
    pub(super) fn render_journal(
        &self,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Option<Stateful<Div>> {
        self.journal_open.then(|| {
            div()
                .id("journal-backdrop")
                .absolute()
                .inset_0()
                // The press that closes them doesn't reach the bell, which would open them again.
                .occlude()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, window, cx| this.close_journal(window, cx)),
                )
                .child(
                    ui::popover(ui)
                        .id("journal")
                        .absolute()
                        .right(px(ui::GAP))
                        .bottom(px(ui::metrics(cx).status_bar + 4.))
                        .w(px(JOURNAL_WIDTH))
                        .max_w(relative(0.94))
                        .overflow_hidden()
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_action(cx.listener(
                            |this, _: &notifications_panel::Hide, window, cx| {
                                this.close_journal(window, cx)
                            },
                        ))
                        .on_action(cx.listener(
                            |this, _: &notifications_panel::FocusEditor, window, cx| {
                                this.focus_active(window, cx)
                            },
                        ))
                        .on_action(cx.listener(
                            |this, _: &notifications_panel::OpenSettings, window, cx| {
                                crate::frame::settings_view::open(
                                    this,
                                    crate::frame::settings_view::Section::Notifications,
                                    window,
                                    cx,
                                )
                            },
                        ))
                        .child(self.notifications_panel.clone()),
                )
        })
    }

    /// The notification center and the journal redraw the window; the plugins also report their
    /// events.
    pub(super) fn right_island_subscriptions(
        notification_center: &Entity<NotificationCenter>,
        notifications_panel: &Entity<NotificationsPanel>,
        plugins: &Entity<PluginStore>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<Subscription> {
        vec![
            cx.observe(notification_center, |_, _, cx| cx.notify()),
            cx.observe(notifications_panel, |_, _, cx| cx.notify()),
            cx.observe(plugins, |_, _, cx| cx.notify()),
            cx.subscribe_in(plugins, window, Self::on_plugin_store_event),
        ]
    }
}
