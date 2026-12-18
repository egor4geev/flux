use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::sync::Arc;
use std::time::{Duration, Instant};

use flux_git::{FileStatus, Stash};
use gpui::prelude::*;
use gpui::{
    Action, AnyElement, App, ClickEvent, Context, DismissEvent, Div, Entity, EventEmitter,
    FocusHandle, Focusable, FontWeight, MouseButton, MouseDownEvent, Pixels, Point, Render,
    ScrollStrategy, SharedString, UniformListScrollHandle, Window, div, px, uniform_list,
};

use crate::base::components::{self as ui, RADIUS_SM};
use crate::base::context_menu::ContextMenu;
use crate::base::dialog::Dialog;
use crate::base::icons::{IconName, file_icon, icon};
use crate::base::motion::{self, Appear, Disclosure, unfold_style};
use crate::base::notifications::Notification;
use crate::base::theme::{self, Theme};
use crate::git::actions::UnstashToBranch;
use crate::git::commit_panel::{row_id, selection};
use crate::git::ui::stash::{
    Apply, Cancel, Clear, Collapse, Drop, Expand, Menu, Open, Pop, Refresh, RepoStashes,
    SelectFirst, SelectLast, SelectNext, SelectPrevious, ShowContextMenu, StashFiles, StashKey,
    StashPanel, StashPanelEvent, StashRow, StashRowKind, UnstashAsBranch, age, build_rows, chevron,
    confirm_drop, diff_sides, now_seconds, rows_under, stash_place, stash_title, unstash,
};
use crate::git::{self, GitStore};
use crate::i18n::{tr, trf, trn};

const ROW_HEIGHT: f32 = 26.;

/// Rows are inset from the island's edges; the highlight is a rounded box inside the row.
const ROW_INSET: f32 = 6.;

const ROW_PADDING: f32 = 6.;

const INDENT: f32 = 14.;

pub(in crate::git::ui::stash) const CHEVRON_WIDTH: f32 = 16.;

const ROW_GROUP: &str = "stash-row";

/// Rows arriving together unfold one after another, this far apart, at most [`ARRIVAL_CAP`] rows'
/// worth.
const ARRIVAL_STEP: Duration = Duration::from_millis(16);

const ARRIVAL_CAP: usize = 12;

impl EventEmitter<StashPanelEvent> for StashPanel {}

impl StashPanel {
    pub fn new(git: Entity<GitStore>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let _ = window;
        let subscriptions = vec![cx.observe(&git, |this, _, cx| this.reload(cx))];
        Self {
            git,
            focus_handle: cx.focus_handle(),
            scroll: UniformListScrollHandle::new(),
            active: false,
            lists: Vec::new(),
            loading: false,
            read_once: false,
            rows: Vec::new(),
            arrivals: HashMap::new(),
            selected: None,
            expanded: HashSet::new(),
            collapsed: HashSet::new(),
            disclosure: Disclosure::default(),
            files: HashMap::new(),
            menu: None,
            _subscriptions: subscriptions,
        }
    }

    /// The tab is shown (its stashes are read now and follow the refs) or hidden.
    pub fn set_active(&mut self, active: bool, cx: &mut Context<Self>) {
        if self.active == active {
            return;
        }
        self.active = active;
        if active {
            self.reload(cx);
        }
    }

    /// Focus in the list; the first row is selected if nothing is.
    pub fn focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus_handle);
        if self.selected_index().is_none() && !self.rows.is_empty() {
            self.select_row(0, ScrollStrategy::Top, cx);
        }
    }

    pub fn contains_focus(&self, window: &Window, cx: &App) -> bool {
        self.focus_handle.contains_focused(window, cx)
            || self
                .menu
                .as_ref()
                .is_some_and(|menu| menu.menu.focus_handle(cx).contains_focused(window, cx))
    }

    // --- Reading ---

    /// Takes the stashes from the hub (the first call for a repository starts reading them).
    fn reload(&mut self, cx: &mut Context<Self>) {
        if !self.active {
            return;
        }
        let count = self.git.read(cx).repos().len();
        type Read = (usize, String, Option<Arc<Vec<Stash>>>);
        let lists: Vec<Read> = self.git.update(cx, |git, cx| {
            (0..count)
                .map(|repo| (repo, git.repo_name(repo), git.stashes(repo, cx)))
                .collect()
        });
        self.loading = lists.iter().any(|(_, _, stashes)| stashes.is_none());
        self.lists = lists
            .into_iter()
            .map(|(repo, name, stashes)| (repo, name, stashes.unwrap_or_default()))
            .collect();
        // What is gone is forgotten; an open stash gets its files.
        let alive: HashSet<(usize, String)> = self
            .lists
            .iter()
            .flat_map(|(repo, _, stashes)| {
                stashes.iter().map(move |stash| (*repo, stash.oid.clone()))
            })
            .collect();
        self.expanded.retain(|id| alive.contains(id));
        self.files.retain(|id, _| alive.contains(id));
        for id in self.expanded.clone() {
            self.load_files(id, cx);
        }
        // What wasn't there before (a new stash) unfolds as it arrives — not the first read.
        let before = (self.read_once && motion::enabled()).then(|| {
            self.rows
                .iter()
                .map(|row| row.key.clone())
                .collect::<HashSet<_>>()
        });
        self.rebuild(cx);
        self.read_once |= !self.loading;
        self.arrivals
            .retain(|_, since| motion::running(*since, motion::SMOOTH));
        let Some(before) = before else {
            return;
        };
        let now = Instant::now();
        let arrived = self.rows.iter().filter(|row| !before.contains(&row.key));
        for (index, row) in arrived.enumerate() {
            let delay = motion::stagger(index, ARRIVAL_STEP, ARRIVAL_CAP);
            self.arrivals.insert(row.key.clone(), now + delay);
        }
    }

    fn load_files(&mut self, id: (usize, String), cx: &mut Context<Self>) {
        if self.files.contains_key(&id) {
            return;
        }
        self.files.insert(id.clone(), StashFiles::Loading);
        let (repo, oid) = id.clone();
        let read = self
            .git
            .update(cx, |git, cx| git.stash_changes(repo, &oid, cx));
        cx.spawn(async move |this, cx| {
            let result = read.await;
            this.update(cx, |this, cx| {
                let files = match result {
                    Ok(files) => StashFiles::Loaded(files),
                    Err(err) => StashFiles::Failed(err.to_string()),
                };
                this.files.insert(id, files);
                this.rebuild(cx);
            })
            .ok();
        })
        .detach();
    }

    fn rebuild(&mut self, cx: &mut Context<Self>) {
        let was_empty = self.rows.is_empty();
        let repos: Vec<RepoStashes> = self
            .lists
            .iter()
            .map(|(repo, name, stashes)| RepoStashes {
                repo: *repo,
                name: name.clone(),
                stashes,
            })
            .collect();
        let several = self.lists.len() > 1;
        self.rows = build_rows(
            &repos,
            several,
            &self.expanded,
            &self.collapsed,
            &self.files,
        );
        let (rows, files) = (&self.rows, &self.files);
        self.disclosure.rows_changed(|key| {
            let range = rows_under(rows, key)?;
            // A stash's files still being read: the note in their place just shows, the files
            // unfold when they come.
            let reading = matches!(key, StashKey::Stash(repo, oid)
                if matches!(files.get(&(*repo, oid.clone())), None | Some(StashFiles::Loading)));
            Some(if reading {
                range.start..range.start
            } else {
                range
            })
        });
        // A selected row that went away: its stash, else its repository's first row.
        if self.selected_index().is_none() {
            self.selected = match self.selected.take() {
                Some(StashKey::File(repo, oid, _) | StashKey::Note(repo, oid)) => {
                    let key = StashKey::Stash(repo, oid);
                    self.rows
                        .iter()
                        .any(|row| row.key == key)
                        .then_some(key)
                        .or_else(|| self.first_row_of(repo))
                }
                Some(StashKey::Stash(repo, _) | StashKey::Repo(repo)) => self.first_row_of(repo),
                // The list has just come: its newest stash is selected, Apply and Pop are ready.
                None if was_empty => self
                    .rows
                    .iter()
                    .find(|row| matches!(row.kind, StashRowKind::Stash(_)))
                    .map(|row| row.key.clone()),
                None => None,
            };
        }
        cx.notify();
    }

    fn first_row_of(&self, repo: usize) -> Option<StashKey> {
        self.rows
            .iter()
            .find(|row| row.repo() == repo && matches!(row.kind, StashRowKind::Stash(_)))
            .map(|row| row.key.clone())
    }

    /// Re-reads every repository's stashes.
    fn refresh(&mut self, _: &Refresh, _: &mut Window, cx: &mut Context<Self>) {
        let count = self.git.read(cx).repos().len();
        self.git.update(cx, |git, cx| {
            for repo in 0..count {
                git.reload_stashes(repo, cx);
            }
        });
    }

    // --- Selection ---

    fn selected_index(&self) -> Option<usize> {
        let selected = self.selected.as_ref()?;
        self.rows.iter().position(|row| row.key == *selected)
    }

    fn selected_row(&self) -> Option<&StashRow> {
        self.selected_index().map(|index| &self.rows[index])
    }

    fn select_row(&mut self, index: usize, strategy: ScrollStrategy, cx: &mut Context<Self>) {
        let Some(row) = self.rows.get(index) else {
            return;
        };
        self.selected = Some(row.key.clone());
        self.scroll.scroll_to_item(index, strategy);
        cx.notify();
    }

    fn move_selection(
        &mut self,
        to: impl FnOnce(Option<usize>, usize) -> usize,
        cx: &mut Context<Self>,
    ) {
        if self.rows.is_empty() {
            return;
        }
        let current = self.selected_index();
        let index = to(current, self.rows.len()).min(self.rows.len() - 1);
        let strategy = match current {
            Some(current) if index < current => ScrollStrategy::Top,
            _ => ScrollStrategy::Bottom,
        };
        self.select_row(index, strategy, cx);
    }

    /// The stash of the selected row (a stash or one of its files) and its repository.
    fn selected_stash(&self) -> Option<(usize, Stash)> {
        let (repo, oid) = match self.selected.as_ref()? {
            StashKey::Stash(repo, oid)
            | StashKey::File(repo, oid, _)
            | StashKey::Note(repo, oid) => (*repo, oid),
            StashKey::Repo(_) => return None,
        };
        self.find_stash(repo, oid).map(|stash| (repo, stash))
    }

    fn find_stash(&self, repo: usize, oid: &str) -> Option<Stash> {
        self.lists
            .iter()
            .find(|(index, _, _)| *index == repo)?
            .2
            .iter()
            .find(|stash| stash.oid == oid)
            .cloned()
    }

    /// The repository the selection is in; with nothing selected, the first one with stashes.
    fn selected_repo(&self) -> Option<usize> {
        self.selected_row().map(StashRow::repo).or_else(|| {
            self.lists
                .iter()
                .find(|(_, _, stashes)| !stashes.is_empty())
                .map(|(repo, _, _)| *repo)
        })
    }

    /// The user opens or closes a node (a click, → / ←, ↵): its chevron turns, the rows it shows
    /// unfold.
    fn set_expanded(&mut self, key: &StashKey, open: bool, cx: &mut Context<Self>) {
        match key {
            StashKey::Repo(repo) => {
                if open {
                    self.collapsed.remove(repo);
                } else {
                    self.collapsed.insert(*repo);
                }
            }
            StashKey::Stash(repo, oid) => {
                let id = (*repo, oid.clone());
                if open {
                    self.expanded.insert(id.clone());
                    self.load_files(id, cx);
                } else {
                    self.expanded.remove(&id);
                }
            }
            _ => return,
        }
        self.disclosure.toggled(key.clone(), open);
        self.rebuild(cx);
    }

    /// → : opens a stash (its files) or a repository; on an open one, goes to its first child.
    fn expand(&mut self, _: &Expand, _: &mut Window, cx: &mut Context<Self>) {
        let Some(index) = self.selected_index() else {
            return;
        };
        let row = self.rows[index].clone();
        if !row.expandable() {
            return;
        }
        if row.expanded {
            self.select_row(index + 1, ScrollStrategy::Bottom, cx);
        } else {
            self.set_expanded(&row.key, true, cx);
        }
    }

    /// ← : closes an open node; otherwise goes to the parent.
    fn collapse(&mut self, _: &Collapse, _: &mut Window, cx: &mut Context<Self>) {
        let Some(index) = self.selected_index() else {
            return;
        };
        let row = self.rows[index].clone();
        if row.expandable() && row.expanded {
            return self.set_expanded(&row.key, false, cx);
        }
        if let Some(parent) = self.rows[..index].iter().rposition(|r| r.depth < row.depth) {
            self.select_row(parent, ScrollStrategy::Top, cx);
        }
    }

    // --- Operations ---

    /// ↵: the diff of a file; on a stash or a repository, opens or closes it.
    fn open(&mut self, _: &Open, window: &mut Window, cx: &mut Context<Self>) {
        let Some(row) = self.selected_row().cloned() else {
            return;
        };
        match &row.key {
            StashKey::File(repo, oid, path) => self.show_diff(*repo, oid, path, window, cx),
            _ if row.expandable() => self.set_expanded(&row.key, !row.expanded, cx),
            _ => {}
        }
    }

    /// The diff of a stashed file: the commit the stash was made on ↔ the stash.
    fn show_diff(
        &mut self,
        repo: usize,
        oid: &str,
        path: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(stash) = self.find_stash(repo, oid) else {
            return;
        };
        let Some(StashFiles::Loaded(files)) = self.files.get(&(repo, oid.to_string())) else {
            return;
        };
        let Some(file) = files.iter().find(|file| file.path == path).cloned() else {
            return;
        };
        let Some(work_dir) = self
            .git
            .read(cx)
            .repos()
            .get(repo)
            .map(|entry| entry.repo.work_dir.clone())
        else {
            return;
        };
        let (left, right) = diff_sides(&stash, &file);
        let action = git::OpenCompareDiff {
            repo,
            path: work_dir.join(path),
            left,
            right,
        };
        window.dispatch_action(Box::new(action), cx);
    }

    fn apply(&mut self, pop: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some((repo, stash)) = self.selected_stash() else {
            return;
        };
        unstash(self.git.clone(), repo, stash, pop, window, cx);
    }

    fn unstash_as_branch(
        &mut self,
        _: &UnstashAsBranch,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some((repo, stash)) = self.selected_stash() else {
            return;
        };
        let action = UnstashToBranch {
            repo,
            oid: stash.oid,
        };
        window.dispatch_action(Box::new(action), cx);
    }

    fn drop_stash(&mut self, _: &Drop, window: &mut Window, cx: &mut Context<Self>) {
        let Some((repo, stash)) = self.selected_stash() else {
            return;
        };
        confirm_drop(self.git.clone(), repo, stash, window, cx);
    }

    fn clear(&mut self, _: &Clear, window: &mut Window, cx: &mut Context<Self>) {
        let Some(repo) = self.selected_repo() else {
            return;
        };
        let count = self
            .lists
            .iter()
            .find(|(index, _, _)| *index == repo)
            .map_or(0, |(_, _, stashes)| stashes.len());
        if count == 0 {
            return;
        }
        let several = self.lists.len() > 1;
        let name = self.git.read(cx).repo_name(repo);
        let question = if several {
            trf("Clear all stashes of {0}?", &[&name])
        } else {
            tr("Clear all stashes?").to_string()
        };
        let detail = trn(
            count,
            "{n} stash will be deleted. This can't be undone.",
            "{n} stashes will be deleted. This can't be undone.",
        );
        let answer = Dialog::warning(question)
            .message(detail)
            .danger(tr("Clear"))
            .cancel(tr("Cancel"))
            .show(window, cx);
        let git = self.git.clone();
        cx.spawn(async move |_, cx| {
            if answer.await != Some(0) {
                return;
            }
            let Ok(task) = git.update(cx, |git, cx| git.clear_stashes(repo, cx)) else {
                return;
            };
            let result = task.await;
            git.update(cx, |git, cx| match result {
                Ok(()) => git.notify(
                    Notification::success(trn(count, "Cleared {n} stash", "Cleared {n} stashes")),
                    cx,
                ),
                Err(err) => git.notify_error(tr("Couldn't clear the stashes"), &err, cx),
            })
            .ok();
        })
        .detach();
    }

    // --- Mouse and menus ---

    fn click_row(
        &mut self,
        key: StashKey,
        click_count: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        window.focus(&self.focus_handle);
        self.selected = Some(key.clone());
        let row = self.rows.iter().find(|row| row.key == key).cloned();
        match row {
            Some(row) if row.expandable() && click_count == 1 => {
                self.set_expanded(&row.key, !row.expanded, cx)
            }
            Some(_) if click_count == 2 => {
                if let StashKey::File(repo, oid, path) = &key {
                    self.show_diff(*repo, oid, path, window, cx);
                }
            }
            _ => {}
        }
        cx.notify();
    }

    fn secondary_click(
        &mut self,
        key: Option<StashKey>,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        window.focus(&self.focus_handle);
        if key.is_some() {
            self.selected = key;
        }
        let row = self.selected_row().cloned();
        let has_stash = self.selected_stash().is_some();
        let file = matches!(row.as_ref().map(|row| &row.key), Some(StashKey::File(..)));
        let stashes = !self.rows.is_empty();
        let menu = cx.new(|cx| {
            ContextMenu::new(window, cx)
                .entry_if(file, tr("Show Diff"), Open)
                .separator()
                .entry_if(has_stash, tr("Apply"), Apply)
                .entry_if(has_stash, tr("Pop"), Pop)
                .entry_if(has_stash, tr("Unstash as Branch…"), UnstashAsBranch)
                .separator()
                .entry_if(has_stash, tr("Drop…"), Drop)
                .entry_if(stashes, tr("Clear…"), Clear)
                .separator()
                .entry(tr("Stash Changes…"), git::StashChanges)
                .entry(tr("Refresh"), Refresh)
        });
        self.open_menu(menu, position, window, cx);
        cx.notify();
    }

    fn open_menu(
        &mut self,
        menu: Entity<ContextMenu>,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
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
    }

    /// Closes the menu (if it is still the same one); Esc in it returns focus to the list.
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
        if had_focus {
            window.focus(&self.focus_handle);
        }
        cx.notify();
    }

    /// ⇧F10: the menu for the selected row, below it.
    fn show_context_menu(
        &mut self,
        _: &ShowContextMenu,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (bounds, offset) = {
            let state = self.scroll.0.borrow();
            (state.base_handle.bounds(), state.base_handle.offset())
        };
        let (index, depth) = self
            .selected_index()
            .map(|index| (index as f32 + 1., self.rows[index].depth))
            .unwrap_or((0., 0));
        let position = gpui::point(
            bounds.left() + px(ROW_INSET + ROW_PADDING + depth as f32 * INDENT + CHEVRON_WIDTH),
            bounds.top() + offset.y + px(index * ROW_HEIGHT),
        );
        self.secondary_click(self.selected.clone(), position, window, cx);
    }

    // --- Rendering ---

    /// The tab's toolbar (the commit window shows it under its tabs): its buttons act on the list.
    pub fn toolbar(&self, window: &Window, cx: &App) -> Div {
        let ui = Theme::ui(cx);
        let has_stash = self.selected_stash().is_some();
        let any = !self.rows.is_empty();
        let focus = self.focus_handle.clone();
        let button = |id: &'static str,
                      name: IconName,
                      label: &'static str,
                      action: Box<dyn Action>,
                      enabled: bool| {
            let keys = ui::shortcut_in(action.as_ref(), &focus, window, cx);
            let focus = focus.clone();
            ui::icon_button(id, name, ui)
                .tooltip(ui::tooltip(label, keys))
                .when(!enabled, |button| button.opacity(0.4))
                .on_click(move |_, window, cx| {
                    if enabled {
                        window.focus(&focus);
                        window.dispatch_action(action.boxed_clone(), cx);
                    }
                })
        };
        div()
            .flex()
            .items_center()
            .gap_0p5()
            .child(button(
                "stash-new",
                IconName::Stash,
                tr("Stash Changes…"),
                Box::new(git::StashChanges),
                true,
            ))
            .child(button(
                "stash-refresh",
                IconName::Refresh,
                tr("Refresh"),
                Box::new(Refresh),
                true,
            ))
            .child(div().w_1())
            .child(button(
                "stash-branch",
                IconName::Branch,
                tr("Unstash as Branch…"),
                Box::new(UnstashAsBranch),
                has_stash,
            ))
            .child(button(
                "stash-drop",
                IconName::Minus,
                tr("Drop…"),
                Box::new(Drop),
                has_stash,
            ))
            .child(button(
                "stash-clear",
                IconName::Trash,
                tr("Clear…"),
                Box::new(Clear),
                any,
            ))
    }

    fn render_row(
        &self,
        index: usize,
        focused: bool,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let ui = Theme::ui(cx);
        let Some(row) = self.rows.get(index) else {
            return div().into_any_element();
        };
        let selected = self.selected.as_ref() == Some(&row.key);
        let now = now_seconds();
        let (glyph, name, name_color, detail): (AnyElement, String, gpui::Hsla, Option<String>) =
            match &row.kind {
                StashRowKind::Repo { name, count } => (
                    icon(IconName::Branch, ui.violet)
                        .size(px(14.))
                        .into_any_element(),
                    name.clone(),
                    ui.foreground,
                    Some(count.to_string()),
                ),
                // The message takes the room; the branch is in the footer and the tooltip.
                StashRowKind::Stash(stash) => (
                    icon(IconName::Stash, ui.amber)
                        .size(px(14.))
                        .into_any_element(),
                    stash_title(stash),
                    ui.foreground,
                    Some(age(now, stash.time)),
                ),
                StashRowKind::File(file) => {
                    let (dir, name) = match file.path.rsplit_once('/') {
                        Some((dir, name)) => (Some(dir.to_string()), name.to_string()),
                        None => (None, file.path.clone()),
                    };
                    (
                        file_icon(&name, &ui).render().into_any_element(),
                        name,
                        git::status_color(file.status, &ui),
                        dir,
                    )
                }
                StashRowKind::Note(text) => (div().into_any_element(), text.clone(), ui.dim, None),
            };
        let strike = matches!(
            &row.kind,
            StashRowKind::File(file) if file.status == FileStatus::Deleted
        );
        let group_row = matches!(row.kind, StashRowKind::Repo { .. });
        let tooltip = match &row.kind {
            StashRowKind::Stash(stash) => {
                Some(format!("{}\n{}", stash.message, stash_place(stash)))
            }
            _ => None,
        };
        let key = row.key.clone();
        let id = row_id(&key);
        let arrived = self
            .arrivals
            .get(&key)
            .map_or(1., |since| motion::animate(*since, motion::SMOOTH, window));
        let (click, secondary) = (key.clone(), key);
        let body = div()
            // An id: the hover backdrop fades.
            .id(("stash-row-body", id))
            .size_full()
            .flex()
            .items_center()
            .gap_1p5()
            .pl(px(ROW_PADDING + row.depth as f32 * INDENT))
            .pr_2()
            .rounded(px(RADIUS_SM))
            .when(!selected, |body| {
                body.group_hover(ROW_GROUP, move |style| style.bg(ui.hover))
            })
            .child(chevron(
                row.expandable(),
                self.disclosure.chevron(&row.key, row.expanded, window),
                ui,
            ))
            .child(glyph)
            .child(
                div()
                    .min_w_0()
                    // A stash's message takes the room (its age goes to the right edge); a file's
                    // directory follows its name, as in the Commit tab.
                    .when(!matches!(row.kind, StashRowKind::File(_)), |name| {
                        name.flex_1()
                    })
                    .truncate()
                    .text_color(name_color)
                    .when(group_row, |name| name.font_weight(FontWeight::MEDIUM))
                    .when(strike, |name| name.line_through())
                    .child(name),
            )
            .children(detail.map(|detail| {
                div()
                    .flex_none()
                    .min_w_0()
                    .max_w(px(120.))
                    .truncate()
                    .text_size(px(theme::TEXT_SM))
                    .text_color(ui.dim)
                    .child(detail)
            }));
        let body = selection(body, ("stash-row-selected", id), selected, focused, ui);
        let row = div()
            .id(index)
            .group(ROW_GROUP)
            .h(px(ROW_HEIGHT))
            .w_full()
            .px(px(ROW_INSET))
            .whitespace_nowrap()
            .when_some(tooltip, |row, text| row.tooltip(ui::tooltip(text, None)))
            .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                this.click_row(click.clone(), event.click_count(), window, cx)
            }))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    this.secondary_click(Some(secondary.clone()), event.position, window, cx)
                }),
            )
            .child(body);
        let unfold = self.disclosure.unfold(index, window).min(arrived);
        unfold_style(row, unfold).into_any_element()
    }

    /// No stashes, no repository, or still reading: it fades in (each of them).
    fn render_empty(&self, cx: &mut Context<Self>) -> AnyElement {
        let ui = Theme::ui(cx);
        let git = self.git.read(cx);
        let (id, glyph, title, hint, button) =
            if git.is_discovering() || (self.loading && self.rows.is_empty()) {
                (
                    0usize,
                    IconName::Refresh,
                    tr("Reading stashes…"),
                    None,
                    false,
                )
            } else if git.repos().is_empty() {
                (
                    1,
                    IconName::Branch,
                    tr("No Git repository"),
                    Some(SharedString::from(trf(
                        "Open a folder with a repository: {0}",
                        &[&crate::base::keymap::shortcut("workspace::Open", "cmd-o")],
                    ))),
                    false,
                )
            } else {
                (
                    2,
                    IconName::Stash,
                    tr("No stashes"),
                    Some(tr("Put local changes aside to come back to them later").into()),
                    true,
                )
            };
        let empty = div()
            .size_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap_2()
            .px_4()
            .child(icon(glyph, ui.dim).size(px(20.)))
            .child(div().text_color(ui.text_muted).child(title))
            .children(hint.map(|hint| {
                div()
                    .text_size(px(theme::TEXT_SM))
                    .text_color(ui.dim)
                    .text_center()
                    .child(hint)
            }))
            .when(button, |empty| {
                empty.child(div().pt_1().child(
                    ui::text_button("stash-empty-new", tr("Stash Changes…"), false, ui).on_click(
                        |_, window, cx| window.dispatch_action(Box::new(git::StashChanges), cx),
                    ),
                ))
            });
        Appear::fade().apply(("stash-empty", id), empty)
    }

    /// Under the list: the selected stash (its name and branch) and Apply / Pop.
    fn render_footer(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let ui = Theme::ui(cx);
        let selected = self.selected_stash();
        let enabled = selected.is_some();
        let caption = selected.as_ref().map(|(_, stash)| stash_place(stash));
        div()
            .flex_none()
            .px_2()
            .pt_2()
            .pb_2()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .h(px(18.))
                    .px_1()
                    .truncate()
                    .text_size(px(theme::TEXT_SM))
                    .text_color(ui.dim)
                    .child(caption.unwrap_or_else(|| tr("Select a stash").to_string())),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_2()
                    .child(
                        ui::primary_button("stash-apply", tr("Apply"), enabled, ui)
                            .tooltip(ui::tooltip(
                                tr("Apply the stash and keep it in the list"),
                                None,
                            ))
                            .when(enabled, |button| {
                                button.on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                                    this.apply(false, window, cx)
                                }))
                            }),
                    )
                    .child(
                        ui::text_button("stash-pop", tr("Pop"), false, ui)
                            .tooltip(ui::tooltip(
                                tr("Apply the stash and drop it from the list"),
                                None,
                            ))
                            .when(!enabled, |button| button.opacity(0.5))
                            .when(enabled, |button| {
                                button.on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                                    this.apply(true, window, cx)
                                }))
                            }),
                    ),
            )
    }
}

impl Focusable for StashPanel {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for StashPanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ui = Theme::ui(cx);
        let focused = self.focus_handle.contains_focused(window, cx)
            || self
                .menu
                .as_ref()
                .is_some_and(|menu| menu.menu.focus_handle(cx).is_focused(window));
        // Arrivals that have unfolded are forgotten.
        self.arrivals
            .retain(|_, since| motion::running(*since, motion::SMOOTH));
        let list = if self.rows.is_empty() {
            self.render_empty(cx)
        } else {
            uniform_list(
                "stash-rows",
                self.rows.len(),
                cx.processor(move |this, range: Range<usize>, window, cx| {
                    range
                        .map(|index| this.render_row(index, focused, window, cx))
                        .collect::<Vec<_>>()
                }),
            )
            .track_scroll(self.scroll.clone())
            .size_full()
            .into_any_element()
        };
        let hints = (focused && !self.rows.is_empty()).then(|| {
            div()
                .flex_none()
                .px_3()
                .pb_1p5()
                .child(ui::hint_bar(&[("↵", tr("diff")), ("⌫", tr("drop"))], ui).gap_3())
        });
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(
                div()
                    .key_context("StashList")
                    .track_focus(&self.focus_handle)
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .on_action(cx.listener(|this, _: &SelectNext, _, cx| {
                        this.move_selection(|current, _| current.map_or(0, |i| i + 1), cx)
                    }))
                    .on_action(cx.listener(|this, _: &SelectPrevious, _, cx| {
                        this.move_selection(
                            |current, _| current.map_or(0, |i| i.saturating_sub(1)),
                            cx,
                        )
                    }))
                    .on_action(
                        cx.listener(|this, _: &SelectFirst, _, cx| {
                            this.move_selection(|_, _| 0, cx)
                        }),
                    )
                    .on_action(cx.listener(|this, _: &SelectLast, _, cx| {
                        this.move_selection(|_, len| len - 1, cx)
                    }))
                    .on_action(cx.listener(Self::expand))
                    .on_action(cx.listener(Self::collapse))
                    .on_action(cx.listener(Self::open))
                    .on_action(
                        cx.listener(|this, _: &Apply, window, cx| this.apply(false, window, cx)),
                    )
                    .on_action(
                        cx.listener(|this, _: &Pop, window, cx| this.apply(true, window, cx)),
                    )
                    .on_action(cx.listener(Self::unstash_as_branch))
                    .on_action(cx.listener(Self::drop_stash))
                    .on_action(cx.listener(Self::clear))
                    .on_action(cx.listener(Self::refresh))
                    .on_action(cx.listener(Self::show_context_menu))
                    .on_action(
                        cx.listener(|_, _: &Cancel, _, cx| cx.emit(StashPanelEvent::FocusEditor)),
                    )
                    .child(
                        div()
                            .id("stash-list")
                            .flex_1()
                            .min_h_0()
                            .pt_0p5()
                            .pb_2()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _, window, _| window.focus(&this.focus_handle)),
                            )
                            .on_mouse_down(
                                MouseButton::Right,
                                cx.listener(|this, event: &MouseDownEvent, window, cx| {
                                    this.secondary_click(None, event.position, window, cx)
                                }),
                            )
                            .child(list),
                    )
                    .children(hints),
            )
            // Apply / Pop when there is a stash to act on; the empty state has its own button.
            .when(!self.rows.is_empty(), |panel| {
                panel
                    .child(ui::divider(ui).mx(px(ui::GAP)))
                    .child(self.render_footer(cx))
            })
            .child(ContextMenu::slot(
                "stash-menu",
                self.menu.as_ref().map(|menu| (&menu.menu, menu.position)),
            ))
    }
}
