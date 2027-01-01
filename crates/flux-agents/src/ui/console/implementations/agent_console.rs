use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::time::Instant;

use gpui::prelude::*;
use gpui::{
    AnyElement, App, Bounds, Context, Entity, EntityId, EventEmitter, FocusHandle, Focusable,
    Pixels, Render, ScrollHandle, SharedString, WeakEntity, Window, div, point, px,
};

use crate::api::{AgentConsoleEvent, SessionRef};
use crate::model::console::{
    ConsoleRowKind, Press, ProjectedRow, RowId, RowKey, Section, TreeOptions, TreeProjection,
    build_console_tree, next_selected_for_live_session, row_names, session_id, step_vertical,
};
use crate::session::AgentSession;
use crate::ui::console::{
    AgentConsole, AnswerOption, ArchiveSelected, CONTEXT, CloseSelected, FilterAgent,
    FolderEditKind, Leave, LiveStrips, NextQuestion, OpenSelected, OpenSelectedInTerminal,
    PluginAction, PressLiveButton, RenameSelected, SelectNext, SelectPrevious, ShowMenu, Shown,
    StopSelected, Waiting,
};
use crate::ui::history::SessionsPopup;
use crate::{AgentStore, history};
use flux_base::agent_registry;
use flux_base::context_menu::ContextMenu;
use flux_base::i18n::tr;
use flux_base::icons::IconName;
use flux_base::input::{InputEvent, TextInput};
use flux_base::motion::{self, Appear, Disclosure, unfold_style};
use flux_base::region_guard::{self, Verdict};
use flux_base::theme;

/// The list keeps away from the island's edges; the highlight of a row is a rounded box inside.
pub(in crate::ui::console) const LIST_INSET: f32 = 10.;

/// The frame around a folder's rows and around those of "Now".
pub(in crate::ui::console) const GROUP_BORDER: f32 = 1.;

/// From a row's highlight to what is in it.
pub(in crate::ui::console) const ROW_PADDING: f32 = 8.;

/// How far a row that has just come (a new session) drops into place.
const ARRIVAL_DROP: f32 = 8.;

impl EventEmitter<AgentConsoleEvent> for AgentConsole {}

impl AgentConsole {
    pub fn new(store: Entity<AgentStore>, _window: &mut Window, cx: &mut Context<Self>) -> Self {
        let filter = cx.new(|cx| {
            TextInput::new(tr("Filter sessions"), cx)
                .icon(IconName::Search)
                .compact()
        });
        let mut subscriptions = vec![
            cx.observe(&store, |_, _, cx| cx.notify()),
            cx.subscribe(&filter, |_, _, _: &InputEvent, cx| cx.notify()),
        ];
        // The console may be drawn from its cache: it follows the country check itself.
        if let Some(guard) = region_guard::global(cx) {
            subscriptions.push(cx.observe(&guard, |this, _, cx| {
                let any_checking = agent_registry::enabled_factories(cx).iter().any(|f| {
                    region_guard::verdict_for(f.descriptor().id.as_str(), cx) == Verdict::Checking
                });
                if !any_checking {
                    this.region_blocked = flux_base::agent_registry::enabled_factories(cx)
                        .iter()
                        .any(|f| {
                            region_guard::verdict_for(f.descriptor().id.as_str(), cx).blocks()
                        });
                }
                cx.notify()
            }));
        }
        store.update(cx, |store, cx| store.refresh_saved(cx));
        Self {
            store,
            focus_handle: cx.focus_handle(),
            filter,
            selected: None,
            hovered: None,
            agent_filter: None,
            now_open: true,
            search_open: false,
            folder_history_open: HashSet::new(),
            collapsed_parents: HashSet::new(),
            folder_edit: None,
            scroll_to_selected: Rc::default(),
            sessions_button: Rc::default(),
            sessions_popup: None,
            picks: HashMap::new(),
            menu: None,
            scroll: ScrollHandle::new(),
            region_blocked: flux_base::agent_registry::enabled_factories(cx)
                .iter()
                .any(|f| region_guard::verdict_for(f.descriptor().id.as_str(), cx).blocks()),
            disclosure: Disclosure::default(),
            shown: None,
            arrivals: HashMap::new(),
            tones: HashMap::new(),
            waiting: HashMap::new(),
            answered: HashMap::new(),
            live: LiveStrips::default(),
            _subscriptions: subscriptions,
        }
    }

    /// Whether the keyboard is in the console (⌘Esc from here goes back to the last chat).
    pub fn contains_focus(&self, window: &Window, cx: &App) -> bool {
        self.focus_handle.contains_focused(window, cx)
            || self
                .menu
                .as_ref()
                .is_some_and(|menu| menu.menu.focus_handle(cx).contains_focused(window, cx))
    }

    /// ⌘Esc: the keyboard to the console, the selection on the active or first session.
    pub fn focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus_handle);
        let rows = self.rows(cx);
        if self
            .selected
            .as_ref()
            .is_none_or(|selected| !rows.iter().any(|row| &row.key == selected))
        {
            self.selected = rows.first().map(|row| row.key.clone());
        }
        cx.notify();
    }

    /// Moves the console selection to a live session in "Now" when its editor tab becomes active,
    /// matching how the project tree follows the active file.
    pub fn select_live_session(&mut self, session: EntityId, cx: &mut Context<Self>) {
        let rows = self.rows(cx);
        let keys: Vec<RowKey> = rows.into_iter().map(|row| row.key).collect();
        if let Some(next) = next_selected_for_live_session(self.selected.as_ref(), &keys, session) {
            self.selected = Some(next);
            self.scroll_to_selected.set(true);
            cx.notify();
        }
    }

    /// "Show in the Agents Console" of a chat's tab: whatever hides the session — a search, the
    /// filter of agents, a collapsed folder, "Now" or its parent session — opens, and it is
    /// selected.
    pub fn reveal_session(&mut self, session: &Entity<AgentSession>, cx: &mut Context<Self>) {
        self.search_open = false;
        self.agent_filter = None;
        self.now_open = true;
        let (folder, parent) = {
            let store = self.store.read(cx);
            (
                store.folder_of_live(session, cx).map(str::to_string),
                store.parent_of_live(session, cx).map(str::to_string),
            )
        };
        if let Some(parent) = parent {
            self.collapsed_parents.remove(&parent);
        }
        if let Some(folder) = folder {
            self.store.update(cx, |store, cx| {
                store.set_folder_collapsed(&folder, false, cx)
            });
        }
        self.select_live_session(session.entity_id(), cx);
        self.scroll_to_selected.set(true);
        cx.notify();
    }

    /// Where the "Sessions" button is while the console is in sight.
    pub fn sessions_button(&self) -> Option<Bounds<Pixels>> {
        self.sessions_button.get()
    }

    /// "Sessions" has opened: its button closes it.
    pub fn note_sessions(&mut self, popup: &Entity<SessionsPopup>) {
        self.sessions_popup = Some(popup.downgrade());
    }

    /// The keyboard is in "Sessions": it is open.
    pub(in crate::ui::console) fn sessions_open(&self, window: &Window, cx: &App) -> bool {
        self.sessions_popup
            .as_ref()
            .and_then(WeakEntity::upgrade)
            .is_some_and(|popup| popup.focus_handle(cx).is_focused(window))
    }

    // --- The rows ---

    fn tree_options(&self, cx: &App) -> TreeOptions {
        TreeOptions {
            agent_filter: self.agent_filter.clone(),
            now_open: self.now_open,
            query: if self.search_open {
                self.filter.read(cx).text()
            } else {
                String::new()
            },
            folder_history_open: self.folder_history_open.clone(),
            collapsed_parents: self.collapsed_parents.clone(),
            editing_folder_id: self.folder_edit.as_ref().and_then(|edit| match &edit.kind {
                FolderEditKind::Rename(id) => Some(id.clone()),
                FolderEditKind::New => None,
            }),
        }
    }

    fn projection(&self, cx: &App) -> TreeProjection {
        let store = self.store.read(cx);
        build_console_tree(store, cx, &self.tree_options(cx))
    }

    pub(in crate::ui::console) fn rows(&self, cx: &App) -> Vec<ProjectedRow> {
        self.projection(cx).rows
    }

    pub(in crate::ui::console) fn selected_row(&self, cx: &App) -> Option<ProjectedRow> {
        let selected = self.selected.as_ref()?;
        self.rows(cx).into_iter().find(|row| &row.key == selected)
    }

    fn move_selection(&mut self, delta: isize, cx: &mut Context<Self>) {
        let keys: Vec<RowKey> = self.rows(cx).into_iter().map(|row| row.key).collect();
        if let Some(next) = step_vertical(&keys, self.selected.as_ref(), delta) {
            self.selected = Some(next);
            self.scroll_to_selected.set(true);
            cx.notify();
        }
    }

    // --- Actions ---

    fn select_previous(&mut self, _: &SelectPrevious, _: &mut Window, cx: &mut Context<Self>) {
        self.move_selection(-1, cx);
    }

    fn select_next(&mut self, _: &SelectNext, _: &mut Window, cx: &mut Context<Self>) {
        self.move_selection(1, cx);
    }

    fn open_selected(&mut self, _: &OpenSelected, _: &mut Window, cx: &mut Context<Self>) {
        let Some(row) = self.selected_row(cx) else {
            return;
        };
        match row.kind {
            ConsoleRowKind::Folder { folder_id, .. } => {
                self.store.update(cx, |store, cx| {
                    store.toggle_folder_collapsed(&folder_id, cx)
                });
            }
            ConsoleRowKind::FolderHistory { folder_id, .. } => {
                if !self.folder_history_open.remove(&folder_id) {
                    self.folder_history_open.insert(folder_id);
                }
                cx.notify();
            }
            ConsoleRowKind::Session { .. } | ConsoleRowKind::Subagent { .. } => {
                if let Some(item) = row.item {
                    cx.emit(AgentConsoleEvent::Open(item));
                }
            }
        }
    }

    fn rename_selected(&mut self, _: &RenameSelected, window: &mut Window, cx: &mut Context<Self>) {
        if self.folder_edit.is_some() || self.filter.focus_handle(cx).is_focused(window) {
            return;
        }
        let Some(row) = self.selected_row(cx) else {
            return;
        };
        match row.kind {
            ConsoleRowKind::Folder { folder_id, .. } => {
                self.start_rename_folder(folder_id, window, cx);
            }
            ConsoleRowKind::FolderHistory { .. } => {}
            ConsoleRowKind::Session { .. } | ConsoleRowKind::Subagent { .. } => {
                if let Some(item) = row.item {
                    cx.emit(AgentConsoleEvent::Rename(item));
                }
            }
        }
    }

    fn open_selected_in_terminal(
        &mut self,
        _: &OpenSelectedInTerminal,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(item) = self.selected_row(cx).and_then(|row| row.item) {
            cx.emit(AgentConsoleEvent::OpenInTerminal(item));
        }
    }

    fn plugin_action(&mut self, action: &PluginAction, _: &mut Window, cx: &mut Context<Self>) {
        let Some(item) = self.selected_row(cx).and_then(|row| row.item) else {
            return;
        };
        if let Some(id) = session_id(&item, cx) {
            crate::hub::run_action(&action.plugin, id, action.action.clone());
        }
        cx.emit(AgentConsoleEvent::PluginAction {
            session: item,
            plugin: action.plugin.clone(),
            action: action.action.clone(),
        });
    }

    /// The actions the window's running plugins add at a session (API 0.6): their titles in the
    /// interface language.
    pub(in crate::ui::console) fn plugin_actions(
        &self,
        cx: &App,
    ) -> Vec<(SharedString, PluginAction)> {
        let Some(plugins) = self.store.read(cx).plugins() else {
            return Vec::new();
        };
        plugins
            .console_actions(cx)
            .into_iter()
            .map(|action| {
                (
                    action.title,
                    PluginAction {
                        plugin: action.plugin,
                        action: action.action,
                    },
                )
            })
            .collect()
    }

    fn stop_selected(&mut self, _: &StopSelected, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(SessionRef::Live(session)) = self.selected_row(cx).and_then(|row| row.item) {
            cx.emit(AgentConsoleEvent::Stop(session));
        }
    }

    fn close_selected(&mut self, _: &CloseSelected, window: &mut Window, cx: &mut Context<Self>) {
        if self.folder_edit.is_some() || self.filter.focus_handle(cx).is_focused(window) {
            return;
        }
        let Some(row) = self.selected_row(cx) else {
            return;
        };
        let is_active = matches!(
            row.kind,
            ConsoleRowKind::Session {
                is_active: true,
                ..
            } | ConsoleRowKind::Subagent {
                is_active: true,
                ..
            }
        );
        if !is_active {
            return;
        }
        let Some(item) = row.item.clone() else {
            return;
        };
        self.select_past(&row, cx);
        cx.emit(AgentConsoleEvent::Close(item));
    }

    fn archive_selected(&mut self, _: &ArchiveSelected, _: &mut Window, cx: &mut Context<Self>) {
        let Some(row) = self.selected_row(cx) else {
            return;
        };
        let Some(item) = row.item.clone() else {
            return;
        };
        self.select_past(&row, cx);
        self.archive(item, cx);
    }

    /// The selection goes to the row after one that leaves (or before it, at the end).
    pub(in crate::ui::console) fn select_past(&mut self, row: &ProjectedRow, cx: &App) {
        let rows = self.rows(cx);
        if let Some(index) = rows.iter().position(|other| other.key == row.key) {
            self.selected = rows
                .get(index + 1)
                .or_else(|| index.checked_sub(1).and_then(|index| rows.get(index)))
                .map(|row| row.key.clone());
        }
    }

    /// The archive: a live session goes through the window (it unloads it, asking when Claude
    /// works); a saved one the store moves itself — and one already there comes back.
    fn archive(&mut self, item: SessionRef, cx: &mut Context<Self>) {
        match item {
            SessionRef::Live(_) => cx.emit(AgentConsoleEvent::Archive(item)),
            SessionRef::Saved(saved) => self.store.update(cx, |store, cx| {
                if store.is_archived(&saved.id) {
                    store.unarchive(&saved.id, cx);
                } else {
                    store.archive(&saved.id, cx);
                }
            }),
        }
        cx.notify();
    }

    fn show_menu_action(&mut self, _: &ShowMenu, window: &mut Window, cx: &mut Context<Self>) {
        let Some(row) = self.selected_row(cx) else {
            return;
        };
        // Without a mouse position: at the top of the list, inset.
        let origin = self.scroll.bounds().origin;
        let position = point(origin.x + px(24.), origin.y + px(24.));
        match row.kind {
            ConsoleRowKind::Folder { .. } => self.open_folder_menu(position, window, cx),
            ConsoleRowKind::FolderHistory { .. } => {}
            ConsoleRowKind::Session { .. } | ConsoleRowKind::Subagent { .. } => {
                self.open_row_menu(position, window, cx);
            }
        }
    }

    fn leave(&mut self, _: &Leave, window: &mut Window, cx: &mut Context<Self>) {
        if self.folder_edit.is_some() {
            self.cancel_folder_edit(true, window, cx);
            return;
        }
        if self.filter.focus_handle(cx).is_focused(window) {
            return self.close_search(window, cx);
        }
        cx.emit(AgentConsoleEvent::Dismiss);
    }

    fn next_question_action(&mut self, _: &NextQuestion, _: &mut Window, cx: &mut Context<Self>) {
        let Some(SessionRef::Live(session)) = self.selected_row(cx).and_then(|row| row.item) else {
            return;
        };
        self.next_question(&session, Press::Key, cx);
    }

    fn answer_option(&mut self, action: &AnswerOption, _: &mut Window, cx: &mut Context<Self>) {
        let Some(row) = self.selected_row(cx) else {
            return;
        };
        let Some(SessionRef::Live(session)) = row.item else {
            return;
        };
        if self.press_live_button(&session, &row.kind, action.0, cx) {
            return;
        }
        // The answer is to the question the row shows.
        match self.waiting.get(&session.entity_id()).cloned() {
            Some((request, Waiting::Permission(_))) => {
                self.answer_permission(&session, &request, action.0, Press::Key, cx)
            }
            Some((request, Waiting::Question(_))) => {
                self.answer(&session, &request, action.0, Press::Key, cx)
            }
            Some((_, Waiting::Plan(_))) | None => {}
        }
    }

    /// An entry of the row's menu about what its agent, or a collapsed subagent of it, runs.
    fn press_live_action(
        &mut self,
        press: &PressLiveButton,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(row) = self.selected_row(cx) else {
            return;
        };
        let Some(SessionRef::Live(session)) = row.item else {
            return;
        };
        let rows = self.live_rows(&session, &row.kind, cx).into_iter();
        if let Some(live) = rows.into_iter().find(|live| live.strip.id == press.run) {
            self.press_live(live.session, press.run, press.action, cx);
        }
    }

    // --- Drawing ---

    /// Before a frame: the rows of "Now" that have come since the last one start dropping into
    /// place (not the first frame's, nor those of "Now" just opened: they unfold); its unfolding
    /// learns where its rows are; what has settled or gone is forgotten.
    fn note_rows(&mut self, rows: &[ProjectedRow], cx: &App) {
        // Until the history is read, "Now" lacks its unloaded sessions: they simply show.
        let history = self.store.read(cx).saved_sessions().is_some();
        let names: Vec<Vec<(Section, RowId)>> = rows.iter().map(|row| row_names(row, cx)).collect();
        if let Some(shown) = &self.shown
            && shown.history
            && history
            && shown.now_open == self.now_open
            && !self.searching(cx)
            && motion::enabled()
        {
            let now = Instant::now();
            for (row, names) in rows.iter().zip(&names) {
                let arrives = row.key.section == Section::Now && row.item.is_some();
                if arrives && !names.iter().any(|name| shown.names.contains(name)) {
                    self.arrivals.insert(row.key.clone(), now);
                }
            }
        }
        self.arrivals.retain(|key, since| {
            motion::running(*since, motion::SMOOTH) && rows.iter().any(|row| &row.key == key)
        });
        self.shown = Some(Shown {
            names: names.into_iter().flatten().collect(),
            now_open: self.now_open,
            history,
        });
        let live: HashSet<EntityId> = rows
            .iter()
            .filter_map(|row| match row.key.id {
                RowId::Live(id) => Some(id),
                RowId::Saved(_) | RowId::Folder(_) | RowId::FolderHistory(_) => None,
            })
            .collect();
        self.tones.retain(|id, _| live.contains(id));
        self.waiting.retain(|id, _| live.contains(id));
        self.answered.retain(|id, _| live.contains(id));
        self.live.shown.retain(|id, _| live.contains(id));
        self.live.all.retain(|id| live.contains(id));
        let now_rows = self.now_open.then(|| {
            let start = rows
                .iter()
                .position(|row| row.key.section == Section::Now)
                .unwrap_or(rows.len());
            start..rows.len()
        });
        self.disclosure.rows_changed(|_| now_rows.clone());
    }

    /// A row as it settles: dropping into place after it came, unfolding with its group.
    fn settle(&self, index: usize, key: &RowKey, row: AnyElement, window: &Window) -> AnyElement {
        if let Some(since) = self.arrivals.get(key) {
            let value = motion::animate(*since, motion::SMOOTH, window);
            if value < 1. {
                return Appear::slide(0., -ARRIVAL_DROP)
                    .curve(motion::SMOOTH)
                    .style(div().child(row), value)
                    .into_any_element();
            }
        }
        let unfold = self.disclosure.unfold(index, window);
        if unfold < 1. {
            return unfold_style(div().child(row), unfold).into_any_element();
        }
        row
    }

    pub(in crate::ui::console) fn render_projected_row(
        &mut self,
        index: usize,
        row: &ProjectedRow,
        focused: bool,
        now_secs: i64,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let rendered = match &row.kind {
            ConsoleRowKind::Folder { .. } => self.render_folder_row(row, focused, cx),
            ConsoleRowKind::FolderHistory { .. } => {
                self.render_folder_history_row(row, focused, cx)
            }
            ConsoleRowKind::Session { is_active, .. }
            | ConsoleRowKind::Subagent { is_active, .. } => {
                if *is_active {
                    self.render_session(index, row, focused, window, cx)
                } else {
                    self.render_saved(index, row, focused, now_secs, cx)
                }
            }
        };
        self.settle(index, &row.key, rendered, window)
    }

    fn render_list(
        &mut self,
        projection: &TreeProjection,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let focused = self.focus_handle.contains_focused(window, cx);
        let rows = &projection.rows;
        let now = history::now_seconds();
        let filtering = self.agent_filter.is_some() || self.searching(cx);
        let list = div()
            .id("claude-console-list")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .px(px(LIST_INSET))
            .pb_3()
            .flex()
            .flex_col()
            .children(self.render_new_folder_row(cx));
        if rows.is_empty() && filtering {
            return list.child(self.render_nothing_found(cx)).into_any_element();
        }
        let nothing = !projection.has_any_folders && projection.now_count == 0;
        if rows.is_empty() && nothing && self.folder_edit.is_none() && self.now_open {
            return list.child(self.render_no_sessions(cx)).into_any_element();
        }
        // The rows of "Now" and its history go after the folders'.
        let folders = rows
            .iter()
            .position(|row| row.key.section == Section::Now)
            .unwrap_or(rows.len());
        list.children(self.render_folder_groups(&rows[..folders], focused, now, window, cx))
            .children(
                (folders < rows.len() || !filtering).then(|| {
                    self.render_now_section(projection, folders, focused, now, window, cx)
                }),
            )
            .when(projection.has_any_folders, |list| {
                list.child(self.render_root_tail_drop_zone(cx))
            })
            .into_any_element()
    }
}

impl Focusable for AgentConsole {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for AgentConsole {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ready = self.store.read(cx).is_ready(cx);
        let body = if ready {
            let projection = self.projection(cx);
            self.note_rows(&projection.rows, cx);
            self.note_presses(&projection.rows, cx);
            self.render_list(&projection, window, cx)
        } else {
            self.render_onboarding(cx)
        };
        let limits = ready.then(|| self.render_limits(cx)).flatten();
        let menu = Some(ContextMenu::slot(
            "claude-console-menu",
            self.menu.as_ref().map(|menu| (&menu.menu, menu.position)),
        ));
        let key_context = if self.folder_edit.is_some() {
            "ClaudeConsole editing"
        } else {
            CONTEXT
        };
        div()
            .key_context(key_context)
            .track_focus(&self.focus_handle)
            .on_action(cx.listener(Self::select_previous))
            .on_action(cx.listener(Self::select_next))
            .on_action(cx.listener(Self::collapse_or_parent))
            .on_action(cx.listener(Self::expand_or_child))
            .on_action(cx.listener(Self::open_selected))
            .on_action(cx.listener(Self::rename_selected))
            .on_action(cx.listener(Self::open_selected_in_terminal))
            .on_action(cx.listener(Self::stop_selected))
            .on_action(cx.listener(Self::plugin_action))
            .on_action(cx.listener(Self::close_selected))
            .on_action(cx.listener(Self::archive_selected))
            .on_action(cx.listener(Self::show_menu_action))
            .on_action(cx.listener(Self::new_session_in_selected_folder))
            .on_action(cx.listener(Self::delete_selected_folder))
            .on_action(cx.listener(Self::move_selected_to_folder))
            .on_action(cx.listener(|this, action: &FilterAgent, _, cx| {
                this.agent_filter = action.0.clone();
                cx.notify();
            }))
            .on_action(cx.listener(Self::focus_filter))
            .on_action(cx.listener(Self::leave))
            .on_action(cx.listener(Self::answer_option))
            .on_action(cx.listener(Self::next_question_action))
            .on_action(cx.listener(Self::press_live_action))
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .font_family(theme::ui_font())
            .text_size(px(theme::TEXT_MD))
            .child(self.measure(cx))
            .child(self.render_header(window, cx))
            .child(self.render_new_chat(ready, cx))
            .children(ready.then(|| self.render_search(cx)).flatten())
            .children(self.render_region_banner(cx))
            .child(body)
            .children(limits)
            .children(menu)
    }
}
