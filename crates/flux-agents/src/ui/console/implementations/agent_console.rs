use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::time::{Instant, SystemTime};

use flux_agent::PendingKind;
use gpui::prelude::*;
use gpui::{
    Action, Animation, AnimationExt, AnyElement, App, ClickEvent, Context, Entity, EntityId,
    EventEmitter, FocusHandle, Focusable, FontWeight, MouseButton, MouseDownEvent, Render,
    ScrollHandle, SharedString, Window, div, point, px,
};

use crate::api::{AgentConsoleEvent, SessionRef};
use crate::model::console::{
    ConsoleRowKind, ProjectedRow, RowId, RowKey, Section, TreeOptions, TreeProjection,
    build_console_tree, next_selected_for_live_session, row_names, session_id, short_when,
    step_vertical, worked_ago,
};
use crate::status::{self, GlanceState, Tone};
use crate::ui::console::{
    AgentConsole, AnswerOption, ArchiveSelected, CONTEXT, CloseSelected, DraggedConsoleSession,
    FOLDER_INDENT, FilterAgent, FocusFilter, FolderEditKind, Leave, NextQuestion, OpenSelected,
    OpenSelectedInTerminal, PluginAction, RenameSelected, SelectNext, SelectPrevious, ShowMenu,
    Shown, StopSelected, Waiting, hollow_dot, install_option, row_element_id, spinner_dot,
};
use crate::{self as agents, AgentStore, CliState, history};
use flux_base::agent_registry;
use flux_base::components::{self as ui, RADIUS_MD, RADIUS_SM};
use flux_base::context_menu::ContextMenu;
use flux_base::i18n::{tr, trf};
use flux_base::icons::{IconName, icon};
use flux_base::input::{InputEvent, TextInput};
use flux_base::motion::{self, Appear, Disclosure, Leaving, TransitionExt, unfold_style};
use flux_base::region_guard::{self, Verdict};
use flux_base::theme::{self, Theme, UiColors};

/// The header, as the commit window's.
pub(in crate::ui::console) const HEADER_HEIGHT: f32 = 46.;

/// Rows are inset from the island's edges; the highlight is a rounded box inside.
pub(in crate::ui::console) const ROW_INSET: f32 = 8.;

pub(in crate::ui::console) const ROW_PADDING: f32 = 12.;

/// The gap between the sessions of "Now" (the author asked for air between them).
const SESSION_GAP: f32 = 6.;

/// The status column of a session: its dot, centred on the title's line.
const STATUS_WIDTH: f32 = 16.;

const STATUS_GAP: f32 = 12.;

/// A history row: one line, the title and when.
const HISTORY_ROW_HEIGHT: f32 = 28.;

/// The height a waiting question slides open to at most (`motion::SMOOTH`).
pub(in crate::ui::console) const OPEN_HEIGHT: f32 = 600.;

/// How many options a question offers in the console (digits 1–9).
pub(in crate::ui::console) const MAX_OPTIONS: usize = 9;

/// The onboarding column's width at most.
const ONBOARDING_WIDTH: f32 = 300.;

/// How far a row that has just come (a new session, one closed into "Recent") drops into place.
const ARRIVAL_DROP: f32 = 8.;

impl EventEmitter<AgentConsoleEvent> for AgentConsole {}

impl AgentConsole {
    pub fn new(store: Entity<AgentStore>, _window: &mut Window, cx: &mut Context<Self>) -> Self {
        let filter = cx.new(|cx| TextInput::new(tr("Filter sessions"), cx).icon(IconName::Search));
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
            recent_open: true,
            week_open: true,
            all_open: false,
            show_archived: false,
            folder_history_open: HashSet::new(),
            collapsed_parents: HashSet::new(),
            folder_edit: None,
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
            cx.notify();
        }
    }

    // --- The rows ---

    fn tree_options(&self, cx: &App) -> TreeOptions {
        TreeOptions {
            agent_filter: self.agent_filter.clone(),
            recent_open: self.recent_open,
            week_open: self.week_open,
            all_open: self.all_open,
            show_archived: self.show_archived,
            query: if self.all_open {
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
        let id = self
            .selected_row(cx)
            .and_then(|row| row.item)
            .and_then(|item| session_id(&item, cx));
        if let Some(id) = id {
            crate::hub::run_action(&action.plugin, id, action.action.clone());
        }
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

    fn focus_filter(&mut self, _: &FocusFilter, window: &mut Window, cx: &mut Context<Self>) {
        if !self.all_open {
            self.all_open = true;
            self.disclosure.toggled(Section::All, true);
        }
        let focus = self.filter.focus_handle(cx);
        window.focus(&focus);
        self.filter.update(cx, |filter, cx| filter.select_all(cx));
        cx.notify();
    }

    fn leave(&mut self, _: &Leave, window: &mut Window, cx: &mut Context<Self>) {
        if self.folder_edit.is_some() {
            self.cancel_folder_edit(true, window, cx);
            return;
        }
        if self.filter.focus_handle(cx).is_focused(window) {
            window.focus(&self.focus_handle);
            cx.notify();
            return;
        }
        cx.emit(AgentConsoleEvent::Dismiss);
    }

    fn next_question_action(&mut self, _: &NextQuestion, _: &mut Window, cx: &mut Context<Self>) {
        let Some(SessionRef::Live(session)) = self.selected_row(cx).and_then(|row| row.item) else {
            return;
        };
        self.next_question(&session, cx);
    }

    fn answer_option(&mut self, action: &AnswerOption, _: &mut Window, cx: &mut Context<Self>) {
        let Some(SessionRef::Live(session)) = self.selected_row(cx).and_then(|row| row.item) else {
            return;
        };
        if self.quick_permission(&session, cx).is_some() {
            self.answer_permission(&session, action.0, cx);
            return;
        }
        self.answer(&session, action.0, cx);
    }

    // --- Drawing ---

    /// The highlight of a row: selected (focused or not), else hovered.
    pub(in crate::ui::console) fn row_fill(
        &self,
        key: &RowKey,
        focused: bool,
        ui: UiColors,
    ) -> Option<gpui::Hsla> {
        if self.selected.as_ref() == Some(key) {
            Some(if focused {
                ui.list_selected
            } else {
                ui.list_selected_inactive
            })
        } else if self.hovered.as_ref() == Some(key) {
            Some(ui.hover)
        } else {
            None
        }
    }

    /// The common part of every session/subagent row: selection, hover, click (open), right click
    /// (menu), and drag source for level-1 sessions.
    pub(in crate::ui::console) fn row_shell(
        &self,
        row: &ProjectedRow,
        focused: bool,
        left_margin: f32,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let key = row.key.clone();
        let selected = self.selected.as_ref() == Some(&key);
        let fill = self
            .row_fill(&key, focused, ui)
            .unwrap_or(gpui::transparent_black());
        let item = row.item.clone();
        let drag_payload = drag_payload_for(row, cx);
        let shell = div()
            .id(row_element_id(&key))
            .relative()
            .ml(px(left_margin))
            .mr(px(ROW_INSET))
            .px(px(ROW_PADDING))
            .rounded(px(RADIUS_MD))
            .cursor_pointer()
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .rounded(px(RADIUS_MD))
                    .with_transition(
                        if selected {
                            "claude-console-selected"
                        } else {
                            "claude-console-fill"
                        },
                        fill,
                        motion::FADE,
                        |layer, fill| layer.bg(fill),
                    ),
            )
            .on_hover(cx.listener({
                let key = key.clone();
                move |this, hovered: &bool, _, cx| {
                    if *hovered {
                        this.hovered = Some(key.clone());
                    } else if this.hovered.as_ref() == Some(&key) {
                        this.hovered = None;
                    }
                    cx.notify();
                }
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener({
                    let key = key.clone();
                    move |this, _: &MouseDownEvent, window, cx| {
                        this.selected = Some(key.clone());
                        window.focus(&this.focus_handle);
                        cx.notify();
                    }
                }),
            )
            .on_click(cx.listener(move |_, event: &ClickEvent, _, cx| {
                if let Some(item) = &item {
                    cx.emit(if event.click_count() >= 2 {
                        AgentConsoleEvent::Open(item.clone())
                    } else {
                        AgentConsoleEvent::Show(item.clone())
                    });
                }
            }))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    this.selected = Some(key.clone());
                    this.open_row_menu(event.position, window, cx);
                }),
            );
        match drag_payload {
            Some(payload) => {
                shell.on_drag(payload, |dragged, _, _, cx| cx.new(|_| dragged.clone()))
            }
            None => shell,
        }
    }

    /// A session of "Now": its dot, its title, what it does; quick actions when hovered or selected.
    fn render_session(
        &mut self,
        index: usize,
        row: &ProjectedRow,
        focused: bool,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let ui = Theme::ui(cx);
        let now = SystemTime::now();
        let (in_folder, orphan_tag, sub_chip) =
            self.session_meta_elements(index, row, false, ui, cx);
        let left_margin = ROW_INSET + if in_folder { FOLDER_INDENT } else { 0. };
        let shell = self
            .row_shell(row, focused, left_margin, ui, cx)
            .py(px(10.))
            .flex()
            .gap(px(STATUS_GAP));
        let status = div()
            .flex_none()
            .w(px(STATUS_WIDTH))
            .h(px(20.))
            .flex()
            .items_center()
            .justify_center();
        let title = |text: SharedString, color| {
            div()
                .truncate()
                .text_size(px(theme::TEXT_MD + 0.5))
                .text_color(color)
                .child(text)
        };
        let Some(item) = &row.item else {
            return div().into_any_element();
        };
        match item {
            SessionRef::Saved(saved) => {
                let agent_badge = agent_registry::descriptor(saved.agent_id.as_str(), cx)
                    .map(|desc| flux_base::icons::agent_brand_icon(&desc, 13., ui));
                shell
                    .child(status.child(hollow_dot(ui)))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(px(3.))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        title(saved.title.clone().into(), ui.text_muted)
                                            .flex_1()
                                            .min_w_0(),
                                    )
                                    .children(agent_badge),
                            )
                            .child(
                                div()
                                    .truncate()
                                    .text_size(px(theme::TEXT_SM))
                                    .text_color(ui.text_muted)
                                    .child(worked_ago(saved.modified, now)),
                            )
                            .children(orphan_tag)
                            .children(sub_chip),
                    )
                    .into_any_element()
            }
            SessionRef::Live(session) => {
                let store = self.store.read(cx);
                let finished = store.finished_at(session.entity_id());
                let unseen = store.is_unseen(session.entity_id());
                let last_worked = store.last_worked(session, cx);
                let desc = session.read(cx).descriptor().clone();
                let model = session.read(cx).model();
                let glance = status::glance(model);
                let mut phrase = status::phrase_for(model, &desc.name, finished.filter(|_| unseen));
                // A conversation not in memory (not shown since the start, or let go out of
                // sight) has no turns to tell "Ready" by: when it last worked.
                if !session.read(cx).has_history()
                    && glance.state == GlanceState::Idle
                    && !(finished.is_some() && unseen)
                {
                    phrase.text.clear();
                }
                // Idle and seen: when it last worked, as an unloaded one reads.
                if phrase.text.is_empty() {
                    phrase.text = last_worked
                        .map(|at| worked_ago(at, now))
                        .unwrap_or_default();
                }
                let done = glance.state == GlanceState::Idle && unseen;
                let has_changes = !model.changed_files.is_empty();
                // A question, permission, or plan waits: it stays open under the session.
                let waiting = !model.pending.is_empty();
                let quick = self.quick_question(session, cx);
                let perm = self.quick_permission(session, cx);
                let plan = model
                    .pending
                    .first()
                    .is_some_and(|pending| matches!(pending.kind, PendingKind::Plan { .. }));
                let request = model.pending.first().map(|pending| pending.id.clone());
                let tone = match phrase.tone {
                    Tone::Accent => ui.accent_text,
                    Tone::Warning => ui.warning,
                    Tone::Success => ui.success,
                    Tone::Error => ui.error,
                    Tone::Muted => ui.text_muted,
                };
                let title_text = session.read(cx).title();
                let id = session.entity_id();
                // A new tone fades in (`motion::FADE`): the phrase in it, or the question.
                let fade = self
                    .note_tone(id, phrase.tone)
                    .map_or(1., |since| motion::animate(since, motion::FADE, window));
                let current = request
                    .clone()
                    .and_then(|request| match (&quick, &perm, plan) {
                        (Some(quick), _, _) => Some((request, Waiting::Question(quick.clone()))),
                        (None, Some(perm), _) => Some((request, Waiting::Permission(perm.clone()))),
                        (None, None, true) => Some((request, Waiting::Plan)),
                        _ => None,
                    });
                self.note_waiting(id, current);
                let mut main = div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(title(title_text, ui.foreground).flex_1().min_w_0())
                            .child(flux_base::icons::agent_brand_icon(&desc, 13., ui)),
                    );
                // A question reads whole (up to three lines); working activity renders as a pill;
                // other phrases are one line.
                main = main.child(if let Some(quick) = &quick {
                    let text = trf("Asks: {0}", &[&quick.current().question]);
                    let text = if quick.questions.len() > 1 {
                        format!("{}/{} · {text}", quick.step + 1, quick.questions.len())
                    } else {
                        text
                    };
                    div()
                        .text_size(px(theme::TEXT_SM))
                        .text_color(tone)
                        .line_clamp(3)
                        .when(fade < 1., |text| text.opacity(fade))
                        .child(text)
                } else if glance.state == GlanceState::Working && !phrase.text.is_empty() {
                    div().flex().child(
                        div()
                            .max_w_full()
                            .truncate()
                            .px(px(7.))
                            .py(px(2.))
                            .rounded(px(RADIUS_SM))
                            .bg(ui.accent_soft)
                            .text_size(px(theme::TEXT_XS + 0.5))
                            .text_color(ui.accent_text)
                            .when(fade < 1., |text| text.opacity(fade))
                            .child(phrase.text),
                    )
                } else {
                    div()
                        .truncate()
                        .text_size(px(theme::TEXT_SM))
                        .text_color(tone)
                        .when(fade < 1., |text| text.opacity(fade))
                        .child(phrase.text)
                });
                let mut extra: Option<AnyElement> = None;
                if let Some(quick) = quick {
                    extra = Some(
                        self.render_options(session, &quick, ui, cx)
                            .into_any_element(),
                    );
                } else if let Some(perm) = perm {
                    extra = Some(
                        self.render_permission(session, &perm, ui, cx)
                            .into_any_element(),
                    );
                } else if plan {
                    extra = Some(self.render_plan(index, session, ui, cx));
                }
                // An answered card collapses, fading, taking no input (`motion::EXIT`).
                if extra.is_none()
                    && let Some(leaving) = self.answered.get(&id)
                {
                    let progress = leaving.progress(window);
                    let card = match &leaving.value {
                        Waiting::Question(quick) => self
                            .render_options(session, quick, ui, cx)
                            .into_any_element(),
                        Waiting::Permission(perm) => self
                            .render_permission(session, perm, ui, cx)
                            .into_any_element(),
                        Waiting::Plan => self.render_plan(index, session, ui, cx),
                    };
                    main = main.child(motion::inert(motion::leaving_style(
                        div()
                            .id("claude-console-answered")
                            .overflow_hidden()
                            .max_h(px(OPEN_HEIGHT * (1. - progress)))
                            .child(card),
                        progress,
                        (0.5, 0.),
                    )));
                }
                // It slides open when the session starts to wait: once per question (the
                // animation's id), then it stays still — no frames asked for after.
                if let (Some(extra), Some(request)) = (extra, request) {
                    let content = div().overflow_hidden().child(extra);
                    main = main.child(if motion::enabled() {
                        let curve = motion::SMOOTH;
                        content
                            .with_animation(
                                SharedString::from(format!("claude-console-open-{request}")),
                                Animation::new(curve.duration())
                                    .with_easing(move |t| curve.ease(t)),
                                |content, delta| {
                                    content
                                        .max_h(px(OPEN_HEIGHT * delta))
                                        .opacity(delta.min(1.))
                                },
                            )
                            .into_any_element()
                    } else {
                        content.into_any_element()
                    });
                }
                // Compact labeled Review / Rollback buttons under a done session with changes.
                if done && has_changes {
                    main = main.child(self.render_done_actions(index, session, ui, cx));
                }
                main = main.children(orphan_tag).children(sub_chip);
                // No tooltip on a waiting session: its question is in the row, and a tooltip would
                // cover the options.
                shell
                    .when(waiting, |shell| {
                        shell
                            .border_1()
                            .border_color(UiColors::tint(ui.warning, 0.35))
                            .bg(UiColors::tint(ui.warning, 0.05))
                    })
                    .when(!waiting, |shell| {
                        shell.tooltip(status::tooltip(session.clone(), finished, false))
                    })
                    .child(status.child(status::dot(
                        &glance,
                        done,
                        ("claude-console-dot", id.as_u64()),
                        ui,
                    )))
                    .child(main)
                    .into_any_element()
            }
        }
    }

    fn render_done_actions(
        &self,
        index: usize,
        session: &gpui::Entity<crate::session::AgentSession>,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let review = session.clone();
        let rollback = session.clone();
        let can_rollback = session.read(cx).capabilities().file_rollback;
        div()
            .mt_1()
            .flex()
            .items_center()
            .gap_1p5()
            .child(
                div()
                    .id(("claude-console-review", index))
                    .h(px(24.))
                    .px(px(8.))
                    .rounded(px(RADIUS_SM))
                    .bg(UiColors::tint(ui.foreground, 0.06))
                    .border_1()
                    .border_color(ui.island_border)
                    .cursor_pointer()
                    .hover(move |s| s.bg(ui.hover))
                    .flex()
                    .items_center()
                    .gap_1()
                    .text_size(px(theme::TEXT_XS + 0.5))
                    .text_color(ui.foreground)
                    .child(icon(IconName::Diff, ui.text_muted).size(px(12.)))
                    .child(tr("Review"))
                    .on_click(cx.listener(move |_, _: &ClickEvent, _, cx| {
                        cx.stop_propagation();
                        cx.emit(AgentConsoleEvent::Review(review.clone()))
                    })),
            )
            .when(can_rollback, |bar| {
                bar.child(
                    div()
                        .id(("claude-console-rollback", index))
                        .h(px(24.))
                        .px(px(8.))
                        .rounded(px(RADIUS_SM))
                        .bg(UiColors::tint(ui.foreground, 0.06))
                        .border_1()
                        .border_color(ui.island_border)
                        .cursor_pointer()
                        .hover(move |s| s.bg(ui.hover))
                        .flex()
                        .items_center()
                        .gap_1()
                        .text_size(px(theme::TEXT_XS + 0.5))
                        .text_color(ui.foreground)
                        .child(icon(IconName::Rollback, ui.text_muted).size(px(12.)))
                        .child(tr("Rollback"))
                        .on_click(cx.listener(move |_, _: &ClickEvent, _, cx| {
                            cx.stop_propagation();
                            cx.emit(AgentConsoleEvent::Rollback(rollback.clone()))
                        })),
                )
            })
            .into_any_element()
    }

    /// The tone of a live session's phrase this frame, and when it changed — the first time it
    /// simply shows.
    fn note_tone(&mut self, id: EntityId, tone: Tone) -> Option<Instant> {
        match self.tones.get_mut(&id) {
            Some((before, since)) => {
                if *before != tone {
                    *before = tone;
                    *since = motion::enabled().then(Instant::now);
                }
                *since
            }
            None => {
                self.tones.insert(id, (tone, None));
                None
            }
        }
    }

    /// What a live session shows open under it this frame (`None` — nothing): a card that has gone
    /// leaves, collapsing; a new one takes the place of one leaving.
    pub(in crate::ui::console) fn note_waiting(
        &mut self,
        id: EntityId,
        now: Option<(String, Waiting)>,
    ) {
        let waits = now.is_some();
        let before = match now {
            Some(now) => self.waiting.insert(id, now),
            None => self.waiting.remove(&id),
        };
        if waits {
            self.answered.remove(&id);
        } else if let Some((_, card)) = before
            && motion::enabled()
        {
            self.answered.insert(id, Leaving::new(card));
        }
        if self.answered.get(&id).is_some_and(Leaving::done) {
            self.answered.remove(&id);
        }
    }

    /// A row of the history or "All": title, subagent chip, context tags, and when it was active.
    fn render_saved(
        &self,
        index: usize,
        row: &ProjectedRow,
        focused: bool,
        now: i64,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let ui = Theme::ui(cx);
        let Some(item) = &row.item else {
            return div().into_any_element();
        };
        let (title, agent_id, modified, archived, saved_for_restore) =
            saved_row_fields(self.store.read(cx), item, cx);
        let (in_folder, tags, sub_chip) =
            self.session_meta_elements(index, row, row.key.section == Section::All, ui, cx);
        let active =
            self.selected.as_ref() == Some(&row.key) || self.hovered.as_ref() == Some(&row.key);
        let restore = saved_for_restore
            .filter(|_| archived && active)
            .map(|saved| {
                ui::text_button(("claude-console-restore", index), tr("Restore"), false, ui)
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        cx.stop_propagation();
                        this.archive(SessionRef::Saved(saved.clone()), cx)
                    }))
            });
        let agent_glyph = flux_base::agent_registry::descriptor(&agent_id, cx)
            .map(|desc| flux_base::icons::agent_brand_icon(&desc, 12., ui))
            .unwrap_or_else(|| {
                icon(IconName::Agents, ui.dim)
                    .size(px(12.))
                    .into_any_element()
            });
        let left_margin = ROW_INSET + if in_folder { FOLDER_INDENT } else { 0. };
        let top_line = div()
            .flex()
            .items_center()
            .gap_2()
            .child(
                div()
                    .flex_none()
                    .w(px(STATUS_WIDTH))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(agent_glyph),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(px(theme::TEXT_SM + 0.5))
                    .text_color(if archived { ui.dim } else { ui.text_muted })
                    .child(title),
            )
            .children(sub_chip)
            .when(archived && restore.is_none(), |row| {
                row.child(icon(IconName::Archive, ui.dim).size(px(13.)))
            })
            .children(restore)
            .when(!(archived && active), |row| {
                row.child(
                    div()
                        .flex_none()
                        .text_size(px(theme::TEXT_XS + 0.5))
                        .text_color(ui.dim)
                        .child(short_when(now, history::seconds(modified))),
                )
            });
        let shell = self
            .row_shell(row, focused, left_margin, ui, cx)
            .pl(px(ROW_PADDING));
        if let Some(tags) = tags {
            shell
                .py(px(5.))
                .flex()
                .flex_col()
                .gap(px(3.))
                .child(top_line)
                .child(div().pl(px(STATUS_WIDTH + 8.)).child(tags))
                .into_any_element()
        } else {
            shell
                .h(px(HISTORY_ROW_HEIGHT))
                .flex()
                .items_center()
                .child(div().w_full().child(top_line))
                .into_any_element()
        }
    }

    /// Whether a history group is open.
    fn group_open(&self, section: Section) -> bool {
        match section {
            Section::Recent => self.recent_open,
            Section::Week => self.week_open,
            Section::All => self.all_open,
            Section::Folders | Section::Now | Section::FolderHistory => true,
        }
    }

    /// A history group's caption: a chevron, the name, the count; a click opens or closes it (the
    /// chevron turns, the rows unfold).
    fn render_group_caption(
        &self,
        section: Section,
        label: SharedString,
        count: Option<usize>,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let ui = Theme::ui(cx);
        let open = self.group_open(section);
        let openness = self.disclosure.chevron(&section, open, window);
        let id: &'static str = match section {
            Section::Recent => "claude-console-recent",
            Section::Week => "claude-console-week",
            _ => "claude-console-all",
        };
        div()
            .id(id)
            .flex_none()
            .mt(px(10.))
            .mx(px(ROW_INSET))
            .px(px(ROW_PADDING - 2.))
            .h(px(28.))
            .rounded(px(RADIUS_SM))
            .flex()
            .items_center()
            .gap_1()
            .cursor_pointer()
            .hover(move |style| style.bg(ui.hover))
            .text_size(px(theme::TEXT_SM))
            .text_color(ui.dim)
            .child(flux_base::icons::chevron(openness, ui.dim).size(px(12.)))
            .child(label)
            .children(
                count.map(|count| div().text_color(ui.text_disabled).child(count.to_string())),
            )
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                match section {
                    Section::Recent => this.recent_open = !this.recent_open,
                    Section::Week => this.week_open = !this.week_open,
                    _ => {
                        this.all_open = !this.all_open;
                        if !this.all_open {
                            this.filter.update(cx, |filter, cx| filter.set_text("", cx));
                            window.focus(&this.focus_handle);
                        }
                    }
                }
                this.disclosure.toggled(section, this.group_open(section));
                cx.notify();
            }))
    }

    /// "Show archived" under the filter of "All".
    fn render_show_archived(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let ui = Theme::ui(cx);
        let state = ui::CheckState::from_bool(self.show_archived);
        div()
            .id("claude-console-show-archived")
            .flex_none()
            .mx(px(ROW_INSET))
            .px(px(ROW_PADDING - 2.))
            .h(px(28.))
            .rounded(px(RADIUS_SM))
            .flex()
            .items_center()
            .gap_2()
            .cursor_pointer()
            .hover(move |style| style.bg(ui.hover))
            .text_size(px(theme::TEXT_SM))
            .text_color(ui.text_muted)
            .child(ui::checkbox("claude-console-show-archived-box", state, ui))
            .child(tr("Show archived"))
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                this.show_archived = !this.show_archived;
                cx.notify();
            }))
    }

    /// Before a frame: the rows that have come since the last one start dropping into place (not
    /// the first frame's, nor "All"'s — typed into its filter, rows come and go at once — nor
    /// those of a group just opened: they unfold); the groups' unfolding learns where their rows
    /// are; what has settled or gone is forgotten.
    fn note_rows(&mut self, rows: &[ProjectedRow], cx: &App) {
        let open = (self.recent_open, self.week_open);
        // Until the history is read, "Now" lacks its unloaded sessions: they simply show.
        let history = self.store.read(cx).saved_sessions().is_some();
        let names: Vec<Vec<(Section, RowId)>> = rows.iter().map(|row| row_names(row, cx)).collect();
        if let Some(shown) = &self.shown
            && shown.history
            && history
            && motion::enabled()
        {
            let now = Instant::now();
            for (row, names) in rows.iter().zip(&names) {
                let arrives = match row.key.section {
                    Section::Now => true,
                    Section::Recent => shown.open.0 == open.0,
                    Section::Week => shown.open.1 == open.1,
                    Section::Folders | Section::FolderHistory | Section::All => false,
                };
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
            open,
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
        let groups: Vec<(Section, Option<Range<usize>>)> =
            [Section::Recent, Section::Week, Section::All]
                .into_iter()
                .map(|section| {
                    let range = self.group_open(section).then(|| {
                        let start = rows.iter().position(|row| row.key.section == section);
                        start.map_or(0..0, |start| {
                            let count = rows[start..]
                                .iter()
                                .take_while(|row| row.key.section == section)
                                .count();
                            start..start + count
                        })
                    });
                    (section, range)
                })
                .collect();
        self.disclosure.rows_changed(|section| {
            groups
                .iter()
                .find(|(group, _)| group == section)
                .and_then(|(_, range)| range.clone())
        });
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

    fn render_projected_row(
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
            ConsoleRowKind::Subagent { .. } => {
                self.render_subagent_row(index, row, focused, now_secs, window, cx)
            }
            ConsoleRowKind::Session { is_active, .. } => {
                if *is_active && row.key.section == Section::Now {
                    self.render_session(index, row, focused, window, cx)
                } else {
                    self.render_saved(index, row, focused, now_secs, cx)
                }
            }
        };
        self.settle(index, &row.key, rendered, window)
    }

    fn render_now_header(&self, count: usize, ui: UiColors, cx: &mut Context<Self>) -> AnyElement {
        div()
            .id("claude-console-now-header")
            .flex_none()
            .mt(px(4.))
            .mx(px(ROW_INSET))
            .py(px(6.))
            .px(px(ROW_PADDING - 2.))
            .rounded(px(RADIUS_SM))
            .flex()
            .items_center()
            .gap_1p5()
            .text_size(px(theme::TEXT_SM))
            .text_color(ui.dim)
            .drag_over::<DraggedConsoleSession>(move |style, dragged, _, _| {
                if dragged.source_folder_id.is_some() {
                    style
                        .bg(ui.drop_target)
                        .border_1()
                        .border_color(UiColors::tint(ui.accent, 0.5))
                } else {
                    style
                }
            })
            .on_drop(cx.listener(|this, dragged: &DraggedConsoleSession, _, cx| {
                if dragged.source_folder_id.is_some() {
                    this.store.update(cx, |store, cx| {
                        store.move_session_to_folder(&dragged.target, None, cx);
                    });
                }
            }))
            .child(tr("Now"))
            .when(count > 0, |c| {
                c.child(div().text_color(ui.text_disabled).child(count.to_string()))
            })
            .into_any_element()
    }

    fn render_list(
        &mut self,
        projection: &TreeProjection,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let ui = Theme::ui(cx);
        let focused = self.focus_handle.contains_focused(window, cx);
        let rows = &projection.rows;
        let now = history::now_seconds();
        let mut list = div()
            .id("claude-console-list")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .pb_3()
            .flex()
            .flex_col();
        list = list.children(self.render_new_folder_row(cx));
        // Level-1 user folders with their active sessions, subagents, and inline History (N).
        let mut folder_block = div().flex().flex_col().gap(px(2.));
        let mut has_folder_rows = false;
        for (index, row) in rows.iter().enumerate() {
            if !is_folder_tree_row(row) {
                continue;
            }
            has_folder_rows = true;
            folder_block =
                folder_block.child(self.render_projected_row(index, row, focused, now, window, cx));
        }
        if has_folder_rows {
            list = list.child(folder_block);
        }
        // Root "Now": unfoldered active sessions (omit empty box when folders have active chats).
        let root_now_rows: Vec<(usize, &ProjectedRow)> = rows
            .iter()
            .enumerate()
            .filter(|(_, row)| row.key.section == Section::Now && !is_folder_tree_row(row))
            .collect();
        if projection.total_active_count == 0 {
            list = list.child(self.render_now_header(0, ui, cx)).child(
                div()
                    .mx(px(ROW_INSET))
                    .px(px(ROW_PADDING))
                    .py(px(6.))
                    .flex()
                    .items_center()
                    .gap_3()
                    .text_size(px(theme::TEXT_SM))
                    .text_color(ui.dim)
                    .child(div().flex_1().child(tr("No sessions")))
                    .child(
                        ui::text_button("claude-console-start", tr("New Session"), false, ui)
                            .on_click(cx.listener(|_, _: &ClickEvent, _, cx| {
                                cx.emit(AgentConsoleEvent::NewSession)
                            })),
                    ),
            );
        } else if projection.root_now_count > 0 {
            list = list.child(self.render_now_header(projection.root_now_count, ui, cx));
            let mut sessions = div().flex().flex_col().gap(px(SESSION_GAP));
            for (index, row) in root_now_rows {
                sessions =
                    sessions.child(self.render_projected_row(index, row, focused, now, window, cx));
            }
            list = list.child(sessions);
        } else if projection.has_any_folders && cx.has_active_drag() {
            list = list.child(self.render_root_drop_zone(cx));
        }
        // Root history groups ("Recent", "This Week") — unfoldered closed sessions only.
        for (section, label, count) in [
            (Section::Recent, tr("Recent"), projection.root_recent_count),
            (Section::Week, tr("This Week"), projection.root_week_count),
        ] {
            if count == 0 {
                continue;
            }
            list = list.child(self.render_group_caption(
                section,
                label.into(),
                Some(count),
                window,
                cx,
            ));
            for (index, row) in rows
                .iter()
                .enumerate()
                .filter(|(_, row)| row.key.section == section)
            {
                list = list.child(self.render_projected_row(index, row, focused, now, window, cx));
            }
        }
        list = list.child(self.render_group_caption(
            Section::All,
            tr("All").into(),
            projection.all_count,
            window,
            cx,
        ));
        if self.all_open {
            let all: Vec<(usize, &ProjectedRow)> = rows
                .iter()
                .enumerate()
                .filter(|(_, row)| row.key.section == Section::All)
                .collect();
            let unfold = all
                .first()
                .map_or(1., |(index, _)| self.disclosure.unfold(*index, window));
            list = list
                .child(unfold_style(
                    div()
                        .mx(px(ROW_INSET + 4.))
                        .mt_1()
                        .mb_1p5()
                        .child(self.filter.clone()),
                    unfold,
                ))
                .child(unfold_style(
                    div().child(self.render_show_archived(cx)),
                    unfold,
                ));
            if all.is_empty() {
                list = list.child(
                    div()
                        .px(px(ROW_INSET + ROW_PADDING + STATUS_WIDTH + STATUS_GAP))
                        .py_1()
                        .text_size(px(theme::TEXT_SM))
                        .text_color(ui.dim)
                        .child(match projection.all_count {
                            None => tr("Reading the sessions…"),
                            Some(_) => tr("Nothing found"),
                        }),
                );
            }
            for (index, row) in all {
                list = list.child(self.render_projected_row(index, row, focused, now, window, cx));
            }
        }
        if projection.has_any_folders {
            list = list.child(self.render_root_tail_drop_zone(cx));
        }
        list.into_any_element()
    }

    /// While `claude` isn't ready: what to do about it.
    fn render_onboarding(&self, cx: &mut Context<Self>) -> AnyElement {
        let ui = Theme::ui(cx);
        let store = self.store.read(cx);
        let column = div()
            .w_full()
            .max_w(px(ONBOARDING_WIDTH))
            .flex()
            .flex_col()
            .items_center()
            .gap_3()
            .text_center();
        let tile = |name: IconName, color: gpui::Hsla| {
            div()
                .size(px(44.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(ui::RADIUS_LG))
                .bg(UiColors::tint(color, 0.14))
                .border_1()
                .border_color(UiColors::tint(color, 0.3))
                .child(icon(name, color).size(px(22.)))
        };
        let heading = |text: SharedString| {
            div()
                .text_size(px(theme::TEXT_LG))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(ui.foreground)
                .child(text)
        };
        let note = |text: SharedString| {
            div()
                .text_size(px(theme::TEXT_SM))
                .text_color(ui.text_muted)
                .child(text)
        };
        let action_button =
            |id: &'static str, label: &'static str, primary: bool, action: Box<dyn Action>| {
                let button = if primary {
                    ui::primary_button(id, label, true, ui)
                } else {
                    ui::text_button(id, label, false, ui)
                };
                button
                    .on_click(move |_, window, cx| window.dispatch_action(action.boxed_clone(), cx))
            };
        let content = match store.cli() {
            CliState::Checking => column
                .child(spinner_dot(ui))
                .child(note(tr("Looking for coding agents…").into())),
            CliState::Missing => column
                .child(tile(IconName::Agents, ui.accent))
                .child(heading(tr("No agents connected").into()))
                .child(note(
                    tr("Connect Claude Code, Google Gemini or ChatGPT in Agents Settings, or install an agent and check again.").into(),
                ))
                .child(
                    div()
                        .w_full()
                        .mt_1()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .children(agents::INSTALL_COMMANDS.iter().enumerate().map(
                            |(index, (title, command))| install_option(index, tr(title), command, ui),
                        )),
                )
                .child(
                    div()
                        .flex()
                        .gap_2()
                        .child(action_button(
                            "claude-open-settings",
                            tr("Agents Settings…"),
                            true,
                            Box::new(agents::OpenSettings),
                        ))
                        .child(action_button(
                            "claude-check-again",
                            tr("Check Again"),
                            false,
                            Box::new(agents::CheckAgain),
                        )),
                ),
            CliState::SignedOut { .. } => {
                let desc = store.factory().descriptor();
                column
                    .child(tile(
                        flux_base::icons::agent_icon_name(&desc.icon),
                        flux_base::icons::agent_brand_color(desc, ui),
                    ))
                    .child(heading(trf("Sign in to {0}", &[&desc.name]).into()))
                    .child(note(
                        trf(
                            "{0} is installed, but sign-in is required. Signing in opens the browser.",
                            &[&desc.full_name],
                        )
                        .into(),
                    ))
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .child(action_button(
                                "claude-sign-in",
                                tr("Sign In"),
                                true,
                                Box::new(agents::SignIn),
                            ))
                            .child(action_button(
                                "claude-open-settings",
                                tr("Agents Settings…"),
                                false,
                                Box::new(agents::OpenSettings),
                            )),
                    )
            }
            CliState::Failed(error) => {
                let desc = store.factory().descriptor();
                column
                    .child(tile(IconName::Warning, ui.warning))
                    .child(heading(trf("{0} doesn't respond", &[&desc.full_name]).into()))
                    .child(
                        div()
                            .w_full()
                            .p_2()
                            .rounded(px(RADIUS_SM))
                            .bg(ui.input_background)
                            .border_1()
                            .border_color(ui.input_border)
                            .text_left()
                            .font_family(theme::code_font())
                            .text_size(px(theme::TEXT_XS))
                            .text_color(ui.text_muted)
                            .child(error.clone()),
                    )
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .child(action_button(
                                "claude-check-again",
                                tr("Check Again"),
                                true,
                                Box::new(agents::CheckAgain),
                            ))
                            .child(action_button(
                                "claude-open-settings",
                                tr("Agents Settings…"),
                                false,
                                Box::new(agents::OpenSettings),
                            )),
                    )
            }
            CliState::NoGitBash => column
                .child(tile(IconName::Warning, ui.warning))
                .child(heading(tr("Claude Code needs Git for Windows").into()))
                .child(note(agents::git_bash_note().into()))
                .child(
                    div().flex().gap_2().child(action_button(
                        "claude-check-again",
                        tr("Check Again"),
                        true,
                        Box::new(agents::CheckAgain),
                    )),
                ),
            // Ready: the list draws instead.
            CliState::Ready { .. } => column,
        };
        div()
            .id("claude-onboarding")
            .flex_1()
            .min_h_0()
            .px_5()
            .py_6()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .child(content)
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
            .size_full()
            .flex()
            .flex_col()
            .font_family(theme::UI_FONT)
            .text_size(px(theme::TEXT_MD))
            .child(self.render_header(cx))
            .children(ready.then(|| self.render_agent_filters(cx)).flatten())
            .children(self.render_region_banner(cx))
            .child(body)
            .children(limits)
            .children(menu)
    }
}

fn drag_payload_for(row: &ProjectedRow, cx: &App) -> Option<DraggedConsoleSession> {
    let (ConsoleRowKind::Session { folder_id, .. }, Some(target)) = (&row.kind, &row.item) else {
        return None;
    };
    let (title, agent_id) = match target {
        SessionRef::Live(session) => {
            let s = session.read(cx);
            (s.title(), s.agent_id().as_str().to_string())
        }
        SessionRef::Saved(saved) => (
            saved.title.clone().into(),
            saved.agent_id.as_str().to_string(),
        ),
    };
    Some(DraggedConsoleSession {
        target: target.clone(),
        title,
        agent_id,
        source_folder_id: folder_id.clone(),
    })
}

fn saved_row_fields(
    store: &AgentStore,
    item: &SessionRef,
    cx: &App,
) -> (
    String,
    String,
    SystemTime,
    bool,
    Option<flux_agent::SavedSession>,
) {
    match item {
        SessionRef::Saved(saved) => (
            saved.title.clone(),
            saved.agent_id.as_str().to_string(),
            saved.modified,
            store.is_archived(&saved.id),
            Some(saved.clone()),
        ),
        SessionRef::Live(session) => {
            let s = session.read(cx);
            let modified = store
                .last_worked(session, cx)
                .unwrap_or_else(SystemTime::now);
            (
                s.title().to_string(),
                s.agent_id().as_str().to_string(),
                modified,
                false,
                None,
            )
        }
    }
}

fn is_folder_tree_row(row: &ProjectedRow) -> bool {
    match &row.kind {
        ConsoleRowKind::Folder { .. } | ConsoleRowKind::FolderHistory { .. } => true,
        ConsoleRowKind::Session { in_folder, .. } | ConsoleRowKind::Subagent { in_folder, .. } => {
            *in_folder
        }
    }
}
