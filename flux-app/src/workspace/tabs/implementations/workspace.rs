use std::path::{Path, PathBuf};

use flux_core::Document;
use gpui::prelude::*;
use gpui::{
    App, Context, DismissEvent, Entity, Focusable, Pixels, Point, Subscription, Window, px,
};

use crate::agents;
use crate::base::icons::IconName;
use crate::base::notification_center::NotificationGroup;
use crate::base::notifications::Notification;
use crate::base::theme::Theme;
use crate::editor::{Editor, EditorEvent};
use crate::i18n::{tr, trf};
use crate::terminal::TerminalGroup;
use crate::workspace::areas::{ShowInProjectTree, TabArea, area_entries, closing_entries};
use crate::workspace::tabs::{Tab, TabItem, TabMenu};
use crate::workspace::{Workspace, owned_editor};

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
                | TabItem::Agent(_)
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
            TabItem::Editor(editor) => editor.read(cx).document().path().map(Path::to_path_buf),
            TabItem::Diff(view) => Some(view.read(cx).path().to_path_buf()),
            TabItem::Merge(view) => Some(view.read(cx).path().to_path_buf()),
            TabItem::Image(view) => view.read(cx).path().map(Path::to_path_buf),
            TabItem::Terminal(_) | TabItem::Log(_) | TabItem::Agent(_) | TabItem::Plugin(..) => {
                None
            }
        }
    }

    /// The active tab, if it is a document.
    pub(crate) fn active_editor(&self) -> Option<Entity<Editor>> {
        self.active_item().and_then(|item| item.editor().cloned())
    }

    /// The active tab, if it is a terminal tab.
    pub(in crate::workspace) fn active_terminal(&self) -> Option<Entity<TerminalGroup>> {
        self.active_item().and_then(|item| item.terminal().cloned())
    }

    pub(in crate::workspace) fn active_item(&self) -> Option<TabItem> {
        self.tabs.get(self.active).map(|tab| tab.item.clone())
    }

    pub(in crate::workspace) fn index_of(&self, editor: &Entity<Editor>) -> Option<usize> {
        self.tabs
            .iter()
            .position(|tab| tab.item.editor() == Some(editor))
    }

    pub(in crate::workspace) fn index_of_terminal(
        &self,
        group: &Entity<TerminalGroup>,
    ) -> Option<usize> {
        self.tabs
            .iter()
            .position(|tab| tab.item.terminal() == Some(group))
    }

    // --- Tabs ---

    /// Makes the tab active and moves focus into it (its editor, or its terminal); the start page
    /// or Automations covering the editor go.
    pub(in crate::workspace) fn activate(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.areas.touch();
        self.bring_forward(index, window, cx);
    }

    /// [`Self::activate`] that isn't the user's: a tab coming back with the project.
    fn bring_forward(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        if index < self.tabs.len() {
            self.active = index;
        }
        self.uncover(window, cx);
        self.select_tab(index, true, window, cx);
    }

    /// The tab becomes the active one; `focus` — the keyboard goes into it (a tab closed behind
    /// Automations leaves the keyboard in them).
    pub(in crate::workspace) fn select_tab(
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
        self.areas.focus(tab.area, item.entity_id());
        // ⌘Esc from the console comes back here.
        if let TabItem::Agent(chat) = &item {
            self.claude_last_chat = Some(chat.downgrade());
            // Its result is seen: the console's "Done" goes.
            let session = chat.read(cx).session().entity_id();
            self.claude
                .update(cx, |store, cx| store.mark_seen(session, cx));
            self.claude_console
                .update(cx, |console, cx| console.select_live_session(session, cx));
        }
        self.sync_areas_in_sight(cx);
        // Into view, gliding (`TabStrip::reveal`).
        let strip = match self.areas.folded() {
            true => TabArea::Center,
            false => self.areas.focused(),
        };
        if let Some(place) = self.focused_strip().iter().position(|tab| *tab == index) {
            self.tab_strip.of(strip).motion.reveal(place);
        }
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
        self.problems
            .update(cx, |panel, cx| panel.set_active_editor(editor.as_ref(), cx));
        self.find_bar
            .update(cx, |bar, cx| bar.set_active_editor(editor, window, cx));
        self.reveal_active(cx);
        self.update_claude_context(cx);
        cx.notify();
    }

    /// Focuses the active tab, or the window itself when there are no tabs.
    pub(in crate::workspace) fn focus_active(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match self.active_item() {
            Some(item) => window.focus(&item.focus_handle(cx)),
            None => window.focus(&self.focus_handle),
        }
    }

    /// No tab has the keyboard: there are none, or it is in the center left empty beside open areas.
    pub(in crate::workspace) fn select_none(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.active = self.tabs.len();
        // Behind the start page or Automations the keyboard stays in them.
        if !self.covered() {
            window.focus(&self.focus_handle);
        }
        self.plugins
            .update(cx, |store, cx| store.set_active_editor(None, cx));
        self.problems
            .update(cx, |panel, cx| panel.set_active_editor(None, cx));
        self.find_bar
            .update(cx, |bar, cx| bar.set_active_editor(None, window, cx));
        self.update_claude_context(cx);
        cx.notify();
    }

    /// gpui scrolls the strip to a tab only if the strip has already been drawn; the request is
    /// lost in its first frame (launching with many files, an area that has just opened). In that
    /// case we repeat it before the next frame.
    pub(in crate::workspace) fn retry_tab_scroll(
        &self,
        area: TabArea,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.tab_strip.of(area).scroll.bounds().size.width > px(0.) {
            return;
        }
        cx.on_next_frame(window, move |this, _, cx| {
            let strip = this.areas.strip(&this.tab_places(), area);
            let shown = strip
                .iter()
                .position(|index| this.tab_look(*index).in_sight());
            if let Some(shown) = shown {
                this.tab_strip.of(area).scroll.scroll_to_item(shown);
            }
            cx.notify();
        });
    }

    pub(in crate::workspace) fn activate_editor(
        &mut self,
        editor: &Entity<Editor>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(index) = self.index_of(editor) {
            self.activate(index, window, cx);
        }
    }

    /// The adjacent tab of the strip, wrapping around: `step` = 1 is the next one, -1 the previous
    /// one.
    pub(in crate::workspace) fn cycle(
        &mut self,
        step: isize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let strip = self.focused_strip();
        if let Some(at) = strip.iter().position(|index| *index == self.active) {
            let next = (at as isize + step).rem_euclid(strip.len() as isize);
            self.activate(strip[next as usize], window, cx);
        }
    }

    /// The tab at `place` of the strip with the keyboard; `None` — its last one.
    pub(in crate::workspace) fn activate_place(
        &mut self,
        place: Option<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let strip = self.focused_strip();
        let index = match place {
            Some(place) => strip.get(place),
            None => strip.last(),
        };
        if let Some(index) = index {
            self.activate(*index, window, cx);
        }
    }

    /// Adds a new tab to the right of the active one; it becomes the active tab.
    pub(in crate::workspace) fn add_document(
        &mut self,
        document: Document,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let editor = self.new_editor(document, window, cx);
        self.add_editor_tab(editor, window, cx);
    }

    /// An editor for a document, on the window's language servers and git.
    pub(in crate::workspace) fn new_editor(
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
        self.follow_problems(&editor, cx);
        editor
    }

    /// A tab for an editor (a new one, or the working copy a diff opened without a tab).
    pub(in crate::workspace) fn add_editor_tab(
        &mut self,
        editor: Entity<Editor>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let subscriptions = self.editor_tab_subscriptions(&editor, cx);
        self.insert_tab(TabItem::Editor(editor), subscriptions, None, window, cx);
    }

    /// What a document's tab follows: the editor's changes and its events.
    pub(in crate::workspace) fn editor_tab_subscriptions(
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
                this.areas.touch();
                this.update_claude_context(cx);
            }
            if let EditorEvent::SaveFailed(reason) = event {
                let name = editor.read(cx).document().display_name();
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
    pub(in crate::workspace) fn add_terminal_tab(
        &mut self,
        group: Entity<TerminalGroup>,
        index: Option<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let subscriptions = self.terminal_tab_subscriptions(&group, window, cx);
        self.insert_tab(TabItem::Terminal(group), subscriptions, index, window, cx);
    }

    pub(in crate::workspace) fn terminal_tab_subscriptions(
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
    pub(in crate::workspace) fn insert_tab_quietly(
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
        let (index, area) = self.opening_place(&item);
        self.tabs.insert(
            index,
            Tab {
                item,
                area,
                _subscriptions: subscriptions,
            },
        );
        cx.notify();
    }

    /// The keyboard is in the active tab of the editor area.
    pub(in crate::workspace) fn typing_in_active_tab(&self, window: &Window, cx: &App) -> bool {
        self.active_item()
            .is_some_and(|item| item.focus_handle(cx).contains_focused(window, cx))
    }

    /// Where a new tab opens: next to the one in sight in the area it was put in, else in the area
    /// with the keyboard; a chat — in the center, wherever the keyboard is.
    pub(in crate::workspace) fn opening_place(&mut self, item: &TabItem) -> (usize, TabArea) {
        let places = self.tab_places();
        let area = self.areas.take_landing().unwrap_or_else(|| match item {
            TabItem::Agent(_) => TabArea::Center,
            _ => self.areas.opening_in(&places),
        });
        (self.areas.landing_place(&places, area, None), area)
    }

    pub(in crate::workspace) fn insert_tab(
        &mut self,
        item: TabItem,
        subscriptions: Vec<Subscription>,
        index: Option<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (next, area) = self.opening_place(&item);
        let index = index.unwrap_or(next).min(self.tabs.len());
        self.tabs.insert(
            index,
            Tab {
                item,
                area,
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
    pub(in crate::workspace) fn remove_tab_at(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if index >= self.tabs.len() {
            return;
        }
        self.areas.close(&self.tab_places(), index);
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
        match self.focused_tab() {
            // A tab closed behind the start page or Automations (its plugin, its session): they
            // stay.
            Some(active) => self.activate_unless_covered(active, window, cx),
            None => self.select_none(window, cx),
        }
    }

    /// The tab becomes the active one without the user asking for it (a tab closed or a chat come
    /// back): forward, as [`Self::activate`] does — but behind the start page or Automations open
    /// meanwhile it waits, and they and the keyboard stay.
    pub(in crate::workspace) fn activate_unless_covered(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.covered() {
            self.select_tab(index, false, window, cx);
        } else {
            self.bring_forward(index, window, cx);
        }
    }

    /// The right button on an editor tab: the tab becomes active and its menu opens at the click —
    /// Close, the file's path, the Finder, Send to Claude.
    pub(in crate::workspace) fn open_tab_menu(
        &mut self,
        editor: &Entity<Editor>,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.activate_editor(editor, window, cx);
        let path = editor.read(cx).document().path().map(Path::to_path_buf);
        let area = self.areas.focused();
        let (at, count) = self.place_in_strip();
        let in_tree = self.tree_panel().is_some();
        let claude = crate::agents::actions::offered(cx);
        let plugins = self.plugins.clone();
        let menu = cx.new(|cx| {
            let menu = crate::base::context_menu::ContextMenu::new(window, cx);
            let menu = closing_entries(menu, at, count);
            // The plugins' items for the tab's file (part 8.2).
            let target = crate::plugins::menus::MenuTarget {
                location: flux_plugin::manifest::MenuLocation::Tab,
                selection: false,
                paths: path.iter().cloned().collect(),
            };
            let menu = area_entries(menu, area);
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
                .entry_if(in_tree, tr("Show in Project Tree"), ShowInProjectTree)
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
