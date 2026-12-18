use std::path::{Path, PathBuf};

use flux_core::Document;
use gpui::{
    App, Context, DismissEvent, Entity, EntityId, FocusHandle, Focusable, Pixels, Point,
    Subscription, Window, prelude::*, px,
};

use super::{CloseTab, Workspace, is_modified, owned_editor};
use crate::agents;
use crate::agents::chat::ClaudeChat;
use crate::base::icons::IconName;
use crate::base::notification_center::NotificationGroup;
use crate::base::notifications::Notification;
use crate::base::theme::Theme;
use crate::editor::diff_view::DiffView;
use crate::editor::merge_view::MergeView;
use crate::editor::{Editor, EditorEvent};
use crate::git::log::GitLogView;
use crate::i18n::{tr, trf};
use crate::media::image_view::ImageView;
use crate::plugins::ToolKey;
use crate::plugins::view::PluginView;
use crate::terminal::group::TerminalGroup;

/// A tab of the editor area.
pub(super) struct Tab {
    pub(super) item: TabItem,
    /// The tab strip and the window title follow the item: an editor's changes, a terminal tab's
    /// events.
    pub(super) _subscriptions: Vec<Subscription>,
}

/// What a tab shows: a document, a terminal tab brought over from the panel, a diff, or the merge
/// tool of a conflicted file.
#[derive(Clone, PartialEq)]
pub(super) enum TabItem {
    Editor(Entity<Editor>),
    Terminal(Entity<TerminalGroup>),
    Diff(Entity<DiffView>),
    Merge(Entity<MergeView>),
    /// A tab of the Git window (the log, a history) brought over from it.
    Log(Entity<GitLogView>),
    /// A Claude session's chat (part «Пульт Claude»: chats live only in tabs).
    Claude(Entity<ClaudeChat>),
    /// A picture: an image file, or Claude's picture from a chat (part 10.2).
    Image(Entity<ImageView>),
    /// A plugin's window that lives among the editor's tabs (`location = "editor"`, API 0.3): a
    /// board, a preview. It stays here — no island to move it to.
    Plugin(ToolKey, Entity<PluginView>),
}

impl TabItem {
    pub(super) fn editor(&self) -> Option<&Entity<Editor>> {
        match self {
            TabItem::Editor(editor) => Some(editor),
            _ => None,
        }
    }

    pub(super) fn terminal(&self) -> Option<&Entity<TerminalGroup>> {
        match self {
            TabItem::Terminal(group) => Some(group),
            _ => None,
        }
    }

    pub(super) fn diff(&self) -> Option<&Entity<DiffView>> {
        match self {
            TabItem::Diff(view) => Some(view),
            _ => None,
        }
    }

    pub(super) fn merge(&self) -> Option<&Entity<MergeView>> {
        match self {
            TabItem::Merge(view) => Some(view),
            _ => None,
        }
    }

    pub(super) fn log(&self) -> Option<&Entity<GitLogView>> {
        match self {
            TabItem::Log(view) => Some(view),
            _ => None,
        }
    }

    pub(super) fn claude(&self) -> Option<&Entity<ClaudeChat>> {
        match self {
            TabItem::Claude(chat) => Some(chat),
            _ => None,
        }
    }

    pub(super) fn image(&self) -> Option<&Entity<ImageView>> {
        match self {
            TabItem::Image(view) => Some(view),
            _ => None,
        }
    }

    /// A plugin window's tab: its tool window.
    pub(super) fn plugin_tool(&self) -> Option<ToolKey> {
        match self {
            TabItem::Plugin(key, _) => Some(*key),
            _ => None,
        }
    }

    pub(super) fn entity_id(&self) -> EntityId {
        match self {
            TabItem::Editor(editor) => editor.entity_id(),
            TabItem::Terminal(group) => group.entity_id(),
            TabItem::Diff(view) => view.entity_id(),
            TabItem::Merge(view) => view.entity_id(),
            TabItem::Log(view) => view.entity_id(),
            TabItem::Claude(chat) => chat.entity_id(),
            TabItem::Image(view) => view.entity_id(),
            TabItem::Plugin(_, view) => view.entity_id(),
        }
    }

    fn focus_handle(&self, cx: &App) -> FocusHandle {
        match self {
            TabItem::Log(view) => view.focus_handle(cx),
            TabItem::Claude(chat) => chat.focus_handle(cx),
            TabItem::Editor(editor) => editor.focus_handle(cx),
            TabItem::Terminal(group) => group.focus_handle(cx),
            TabItem::Diff(view) => view.focus_handle(cx),
            TabItem::Merge(view) => view.focus_handle(cx),
            TabItem::Image(view) => view.focus_handle(cx),
            TabItem::Plugin(_, view) => view.focus_handle(cx),
        }
    }

    /// Unsaved changes: a document's, or those of the working copy a diff opened without a tab.
    pub(super) fn is_modified(&self, cx: &App) -> bool {
        match self {
            TabItem::Editor(editor) => is_modified(editor, cx),
            TabItem::Diff(view) => owned_editor(view, cx).is_some_and(|e| is_modified(&e, cx)),
            TabItem::Merge(view) => view.read(cx).is_modified(cx),
            TabItem::Terminal(_)
            | TabItem::Log(_)
            | TabItem::Claude(_)
            | TabItem::Image(_)
            | TabItem::Plugin(..) => false,
        }
    }
}

/// The context menu of an editor tab, at the click.
pub(super) struct TabMenu {
    pub(super) menu: Entity<crate::base::context_menu::ContextMenu>,
    pub(super) position: Point<Pixels>,
    _subscriptions: [Subscription; 2],
}

impl Workspace {
    /// The documents of the window: in tabs, and the working copies diffs opened without a tab.
    pub(crate) fn editors(&self, cx: &App) -> Vec<Entity<Editor>> {
        let mut editors: Vec<Entity<Editor>> = Vec::new();
        for tab in &self.tabs {
            let editor = match &tab.item {
                TabItem::Editor(editor) => Some(editor.clone()),
                TabItem::Diff(view) => owned_editor(view, cx),
                TabItem::Terminal(_)
                | TabItem::Merge(_)
                | TabItem::Log(_)
                | TabItem::Claude(_)
                | TabItem::Image(_)
                | TabItem::Plugin(..) => None,
            };
            if let Some(editor) = editor
                && !editors.contains(&editor)
            {
                editors.push(editor);
            }
        }
        editors
    }

    /// The file of the active tab: a document's, or the file a diff shows.
    pub(crate) fn active_path(&self, cx: &App) -> Option<PathBuf> {
        match self.active_item()? {
            TabItem::Editor(editor) => editor.read(cx).document.path().map(Path::to_path_buf),
            TabItem::Diff(view) => Some(view.read(cx).path().to_path_buf()),
            TabItem::Merge(view) => Some(view.read(cx).path().to_path_buf()),
            TabItem::Image(view) => view.read(cx).path().map(Path::to_path_buf),
            TabItem::Terminal(_) | TabItem::Log(_) | TabItem::Claude(_) | TabItem::Plugin(..) => {
                None
            }
        }
    }

    /// The active tab, if it is a document.
    pub(crate) fn active_editor(&self) -> Option<Entity<Editor>> {
        self.active_item().and_then(|item| item.editor().cloned())
    }

    /// The active tab, if it is a terminal tab.
    pub(super) fn active_terminal(&self) -> Option<Entity<TerminalGroup>> {
        self.active_item().and_then(|item| item.terminal().cloned())
    }

    pub(super) fn active_item(&self) -> Option<TabItem> {
        self.tabs.get(self.active).map(|tab| tab.item.clone())
    }

    pub(super) fn index_of(&self, editor: &Entity<Editor>) -> Option<usize> {
        self.tabs
            .iter()
            .position(|tab| tab.item.editor() == Some(editor))
    }

    pub(super) fn index_of_terminal(&self, group: &Entity<TerminalGroup>) -> Option<usize> {
        self.tabs
            .iter()
            .position(|tab| tab.item.terminal() == Some(group))
    }

    // --- Tabs ---

    /// Makes the tab active and moves focus into it (its editor, or its terminal); Automations
    /// covering the editor go.
    pub(super) fn activate(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        if index < self.tabs.len() {
            self.active = index;
        }
        self.leave_flows(window, cx);
        self.select_tab(index, true, window, cx);
    }

    /// The tab becomes the active one; `focus` — the keyboard goes into it (a tab closed behind
    /// Automations leaves the keyboard in them).
    fn select_tab(
        &mut self,
        index: usize,
        focus: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(tab) = self.tabs.get(index) else {
            return;
        };
        let item = tab.item.clone();
        if focus {
            window.focus(&item.focus_handle(cx));
        }
        self.active = index;
        // ⌘Esc from the console comes back here.
        if let TabItem::Claude(chat) = &item {
            self.claude_last_chat = Some(chat.downgrade());
            // Its result is seen: the console's "Done" goes.
            let session = chat.read(cx).session().entity_id();
            self.claude
                .update(cx, |store, cx| store.mark_seen(session, cx));
            self.claude_console
                .update(cx, |console, cx| console.select_live_session(session, cx));
        }
        self.sync_tabs_in_sight(cx);
        // Into view, gliding (`TabStrip::reveal`).
        self.tab_strip.reveal(index);
        self.status_message = None;
        if let TabItem::Terminal(group) = &item {
            group.update(cx, |group, cx| group.clear_bell(cx));
        }
        if let TabItem::Image(view) = &item {
            self.sync_svg_text(view, cx);
        }
        // A terminal tab has no find bar: it searches its output itself.
        let editor = item.editor().cloned();
        self.plugins
            .update(cx, |store, cx| store.set_active_editor(editor.as_ref(), cx));
        self.find_bar
            .update(cx, |bar, cx| bar.set_active_editor(editor, window, cx));
        self.reveal_active(cx);
        self.update_claude_context(cx);
        cx.notify();
    }

    /// Focuses the active tab, or the window itself when there are no tabs.
    pub(super) fn focus_active(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.active_item() {
            Some(item) => window.focus(&item.focus_handle(cx)),
            None => window.focus(&self.focus_handle),
        }
    }

    /// gpui scrolls the strip to a tab only if the strip has already been drawn; the request is
    /// lost in its first frame (launching with many files). In that case we repeat it before the
    /// next frame.
    pub(super) fn retry_tab_scroll(&self, window: &mut Window, cx: &mut Context<Self>) {
        if self.tab_scroll.bounds().size.width > px(0.) {
            return;
        }
        cx.on_next_frame(window, |this, _, cx| {
            this.tab_scroll.scroll_to_item(this.active);
            cx.notify();
        });
    }

    pub(super) fn activate_editor(
        &mut self,
        editor: &Entity<Editor>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(index) = self.index_of(editor) {
            self.activate(index, window, cx);
        }
    }

    /// The adjacent tab, wrapping around: `step` = 1 is the next one, -1 the previous one.
    pub(super) fn cycle(&mut self, step: isize, window: &mut Window, cx: &mut Context<Self>) {
        let len = self.tabs.len() as isize;
        if len > 0 {
            let index = (self.active as isize + step).rem_euclid(len);
            self.activate(index as usize, window, cx);
        }
    }

    /// Adds a new tab to the right of the active one; it becomes the active tab.
    pub(super) fn add_document(
        &mut self,
        document: Document,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let editor = self.new_editor(document, window, cx);
        self.add_editor_tab(editor, window, cx);
    }

    /// An editor for a document, on the window's language servers and git.
    pub(super) fn new_editor(
        &mut self,
        document: Document,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<Editor> {
        let editor = cx.new(|cx| Editor::new(document, window, cx));
        self.lsp.update(cx, |store, cx| store.register(&editor, cx));
        self.git.update(cx, |store, cx| store.register(&editor, cx));
        self.plugins
            .update(cx, |store, cx| store.register(&editor, cx));
        editor
    }

    /// A tab for an editor (a new one, or the working copy a diff opened without a tab).
    pub(super) fn add_editor_tab(
        &mut self,
        editor: Entity<Editor>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let subscriptions = self.editor_tab_subscriptions(&editor, cx);
        self.insert_tab(TabItem::Editor(editor), subscriptions, None, window, cx);
    }

    /// What a document's tab follows: the editor's changes and its events.
    pub(super) fn editor_tab_subscriptions(
        &mut self,
        editor: &Entity<Editor>,
        cx: &mut Context<Self>,
    ) -> Vec<Subscription> {
        // A document's path changes on "Save As": the tree then shows the new file.
        let observer = cx.observe(editor, |this, _, cx| {
            this.reveal_active(cx);
            cx.notify()
        });
        let events = cx.subscribe(editor, |this, editor, event: &EditorEvent, cx| {
            if matches!(event, EditorEvent::SelectionsChanged)
                && this.active_editor().as_ref() == Some(&editor)
            {
                this.update_claude_context(cx);
            }
            if let EditorEvent::SaveFailed(reason) = event {
                let name = editor.read(cx).document.display_name();
                let notification = Notification::error(trf("Couldn't save {0}", &[&name]))
                    .body(reason.clone())
                    .group(NotificationGroup::Files);
                this.notify(notification, cx)
            }
        });
        vec![observer, events]
    }

    /// Adds a terminal tab (moved from the panel) at `index`, by default to the right of the
    /// active tab; it becomes the active tab.
    pub(super) fn add_terminal_tab(
        &mut self,
        group: Entity<TerminalGroup>,
        index: Option<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let subscriptions = self.terminal_tab_subscriptions(&group, window, cx);
        self.insert_tab(TabItem::Terminal(group), subscriptions, index, window, cx);
    }

    pub(super) fn terminal_tab_subscriptions(
        &mut self,
        group: &Entity<TerminalGroup>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<Subscription> {
        vec![
            cx.subscribe_in(group, window, Self::on_terminal_tab_event),
            cx.observe(group, |_, _, cx| cx.notify()),
        ]
    }

    /// Adds a tab next to the active one without taking the keyboard (a proposal's diff or a
    /// plugin's terminal opened without `focus`). When the keyboard is in the active tab, the new tab waits behind
    /// it: bringing it forward would hide what the user is typing into, and the keys would go
    /// nowhere. Otherwise it comes forward, and the keyboard stays where it is.
    pub(super) fn insert_tab_quietly(
        &mut self,
        item: TabItem,
        subscriptions: Vec<Subscription>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.typing_in_active_tab(window, cx) {
            let focused = window.focused(cx);
            self.insert_tab(item, subscriptions, None, window, cx);
            if let Some(focused) = focused {
                window.focus(&focused);
            }
            return;
        }
        let index = (self.active + 1).min(self.tabs.len());
        self.tabs.insert(
            index,
            Tab {
                item,
                _subscriptions: subscriptions,
            },
        );
        cx.notify();
    }

    /// The keyboard is in the active tab of the editor area.
    pub(super) fn typing_in_active_tab(&self, window: &Window, cx: &App) -> bool {
        self.active_item()
            .is_some_and(|item| item.focus_handle(cx).contains_focused(window, cx))
    }

    pub(super) fn insert_tab(
        &mut self,
        item: TabItem,
        subscriptions: Vec<Subscription>,
        index: Option<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let index = index
            .unwrap_or(if self.tabs.is_empty() {
                0
            } else {
                self.active + 1
            })
            .min(self.tabs.len());
        self.tabs.insert(
            index,
            Tab {
                item,
                _subscriptions: subscriptions,
            },
        );
        self.notice = None;
        self.activate(index, window, cx);
    }

    /// Removes a document's tab.
    pub(crate) fn remove_tab(
        &mut self,
        editor: &Entity<Editor>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(index) = self.index_of(editor) {
            self.remove_tab_at(index, window, cx);
        }
    }

    /// Removes the tab at `index` (its item is dropped unless someone else holds it: a terminal tab
    /// moving to the panel). If it was active, focus moves to a neighboring one (the right one; for
    /// the last tab, the left one); with no tabs left, to the window itself.
    pub(super) fn remove_tab_at(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if index >= self.tabs.len() {
            return;
        }
        let tab = self.tabs.remove(index);
        // A plugin's window closed with its tab: the plugin hears `tool-window-hidden` — and, for
        // a tab of a window with tabs, `tab-closed` (API 0.5).
        if let TabItem::Plugin(key, view) = &tab.item {
            view.update(cx, |view, cx| view.set_visible(false, cx));
            let key = *key;
            self.plugins.update(cx, |store, cx| {
                store.tool_window_visibility(key, false);
                store.tab_closed(key, cx);
            });
        }
        drop(tab);
        if self.tabs.is_empty() {
            self.active = 0;
            // Behind Automations the keyboard stays in them.
            if !self.flows_open {
                window.focus(&self.focus_handle);
            }
            self.plugins
                .update(cx, |store, cx| store.set_active_editor(None, cx));
            self.find_bar
                .update(cx, |bar, cx| bar.set_active_editor(None, window, cx));
            self.update_claude_context(cx);
            return cx.notify();
        }
        let active = if index < self.active {
            self.active - 1
        } else {
            self.active.min(self.tabs.len() - 1)
        };
        // A tab closed behind Automations (its plugin, its session): they stay.
        self.activate_unless_flows(active, window, cx);
    }

    /// The tab becomes the active one without the user asking for it (a tab closed or a chat come
    /// back): forward, as [`Self::activate`] does — but behind Automations open meanwhile it waits,
    /// and they and the keyboard stay.
    pub(super) fn activate_unless_flows(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.flows_open {
            self.select_tab(index, false, window, cx);
        } else {
            self.activate(index, window, cx);
        }
    }

    /// The right button on an editor tab: the tab becomes active and its menu opens at the click —
    /// Close, the file's path, the Finder, Send to Claude.
    pub(super) fn open_tab_menu(
        &mut self,
        editor: &Entity<Editor>,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.activate_editor(editor, window, cx);
        let path = editor.read(cx).document.path().map(Path::to_path_buf);
        let claude = crate::agents::actions::offered(cx);
        let plugins = self.plugins.clone();
        let menu = cx.new(|cx| {
            let menu = crate::base::context_menu::ContextMenu::new(window, cx)
                .entry(tr("Close Tab"), CloseTab);
            // The plugins' items for the tab's file (part 8.2).
            let target = crate::plugins::menus::MenuTarget {
                location: flux_plugin::manifest::MenuLocation::Tab,
                selection: false,
                paths: path.iter().cloned().collect(),
            };
            let Some(path) = path else {
                return crate::plugins::menus::append(menu, &plugins, &target, cx);
            };
            let menu = menu
                .separator()
                .submenu(tr("Copy Path/Reference"), |copy| {
                    copy.entry(
                        tr("Absolute Path"),
                        crate::frame::editor_menu::CopyAbsolutePath,
                    )
                    .entry(
                        tr("Path From Project Root"),
                        crate::frame::editor_menu::CopyPathFromRoot,
                    )
                    .entry(tr("File Name"), crate::frame::editor_menu::CopyFileName)
                })
                .entry(
                    tr("Reveal in Finder"),
                    crate::frame::editor_menu::RevealInFinder,
                );
            let menu = if claude {
                let default_agent = crate::base::agent_registry::default_enabled_factory(cx);
                match default_agent {
                    Some(factory) => {
                        let ui = Theme::ui(cx);
                        let desc = factory.descriptor();
                        menu.separator().entry_with_icon(
                            trf("Send to {0}", &[&desc.name]),
                            crate::base::icons::agent_icon_name(&desc.icon),
                            crate::base::icons::agent_brand_color(desc, ui),
                            crate::agents::actions::SendPathsToClaude(vec![path]),
                        )
                    }
                    None => menu,
                }
            } else {
                let ui = Theme::ui(cx);
                menu.separator().entry_with_icon(
                    tr("Connect an agent…"),
                    IconName::Agents,
                    ui.text_muted,
                    agents::OpenSettings,
                )
            };
            crate::plugins::menus::append(menu, &plugins, &target, cx)
        });
        self.show_menu(menu, position, window, cx);
    }

    /// Shows a context menu at a window point (a tab's, a status bar item's) until it is dismissed;
    /// the focus comes back to the active item.
    pub(crate) fn show_menu(
        &mut self,
        menu: Entity<crate::base::context_menu::ContextMenu>,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let focus = menu.focus_handle(cx);
        let subscriptions = [
            cx.subscribe_in(&menu, window, |this, menu, _: &DismissEvent, window, cx| {
                this.close_tab_menu(menu, window, cx)
            }),
            cx.on_focus_out(&focus, window, {
                let menu = menu.clone();
                move |this, _, window, cx| this.close_tab_menu(&menu, window, cx)
            }),
        ];
        window.focus(&focus);
        self.tab_menu = Some(TabMenu {
            menu,
            position,
            _subscriptions: subscriptions,
        });
        cx.notify();
    }

    fn close_tab_menu(
        &mut self,
        menu: &Entity<crate::base::context_menu::ContextMenu>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.tab_menu.as_ref().is_none_or(|open| open.menu != *menu) {
            return;
        }
        let had_focus = menu.focus_handle(cx).contains_focused(window, cx);
        self.tab_menu = None;
        if had_focus {
            self.focus_active(window, cx);
        }
        cx.notify();
    }
}
