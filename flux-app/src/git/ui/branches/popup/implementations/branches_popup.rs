use std::collections::HashSet;
use std::ops::Range;
use std::rc::Rc;
use std::time::Duration;

use flux_git::RefKind;
use gpui::prelude::*;
use gpui::{
    Action, AnyElement, App, ClickEvent, Context, DismissEvent, Entity, EventEmitter, FocusHandle,
    Focusable, FontWeight, MouseButton, MouseDownEvent, Render, ScrollStrategy, SharedString,
    UniformListScrollHandle, Window, div, px, uniform_list,
};

use crate::base::components::{self as ui, RADIUS_SM};
use crate::base::icons::{IconName, folder_icon, icon};
use crate::base::input::{InputEvent, TextInput};
use crate::base::motion;
use crate::base::picker::highlighted_text;
use crate::base::theme::{self, Theme, UiColors};
use crate::git::ui::branches::popup::{
    BranchRow, BranchesPopup, Collapse, Confirm, Dismiss, Expand, NodeKey, RepoInput, Row, RowKind,
    SelectNext, SelectNextPage, SelectPrevious, SelectPreviousPage, Submenu, ToggleFavorite,
    build_rows, row_id, submenu_items,
};
use crate::git::{self, GitStore};
use crate::i18n::{tr, trf};

/// The popover, its parts and its rows.
pub(in crate::git::ui::branches::popup) const WIDTH: f32 = 440.;

const HEADER_HEIGHT: f32 = 44.;

const FOOTER_HEIGHT: f32 = 34.;

const ROW_HEIGHT: f32 = 28.;

/// Rows are inset from the popover's edges; the list from the header and the footer.
const LIST_INSET: f32 = 6.;

/// How many rows show without scrolling.
const MAX_VISIBLE_ROWS: usize = 14;

const INDENT: f32 = 14.;

const ROW_PADDING: f32 = 6.;

const CHEVRON_WIDTH: f32 = 16.;

/// The submenu: its width, its distance from the popover, its inset (as the context menu).
const SUBMENU_MIN_WIDTH: f32 = 250.;

/// The pointer rests on a branch this long before its actions show, as in JetBrains' popup…
const HOVER_OPEN_DELAY: Duration = Duration::from_millis(150);

/// …and this long on another row before an open submenu gives way: the pointer crosses rows on its
/// way into the submenu.
const HOVER_SWITCH_DELAY: Duration = Duration::from_millis(300);

const SUBMENU_GAP: f32 = 4.;

const SUBMENU_PADDING: f32 = 5.;

// --- The popup ---

impl EventEmitter<DismissEvent> for BranchesPopup {}

impl BranchesPopup {
    pub(in crate::git::ui::branches::popup) fn new(
        git: Entity<GitStore>,
        current_repo: Option<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let previous_focus = window.focused(cx);
        let query =
            cx.new(|cx| TextInput::new(tr("Search for branches and actions"), cx).borderless());
        let subscriptions = vec![
            cx.subscribe_in(&query, window, |this, _, event, _, cx| match event {
                InputEvent::Changed => this.query_changed(cx),
            }),
            // Refs come and go (a fetch, a checkout): the rows follow, the selection stays on its
            // row.
            cx.observe(&git, |this, _, cx| this.rebuild(cx)),
        ];
        git.update(cx, |git, cx| {
            for repo in 0..git.repos().len() {
                git.reload_refs(repo, cx);
            }
        });
        let mut popup = Self {
            git,
            query,
            rows: Vec::new(),
            selected: 0,
            toggled: HashSet::new(),
            disclosure: Default::default(),
            placement: Rc::default(),
            submenu: None,
            hovered: None,
            hover_task: None,
            scroll: UniformListScrollHandle::new(),
            previous_focus,
            current_repo,
            _subscriptions: subscriptions,
        };
        popup.rebuild(cx);
        popup.select_initial(cx);
        popup
    }

    fn inputs(&self, cx: &App) -> Vec<RepoInput> {
        let git = self.git.read(cx);
        git.repos()
            .iter()
            .enumerate()
            .map(|(repo, entry)| {
                let refs = entry.refs.clone();
                let favorites = refs
                    .local
                    .iter()
                    .chain(&refs.remote)
                    .chain(&refs.tags)
                    .filter(|reference| git.is_favorite(repo, &reference.name))
                    .map(|reference| reference.name.clone())
                    .collect();
                RepoInput {
                    repo,
                    name: git.repo_name(repo),
                    branch: entry.status.branch.label(),
                    refs,
                    favorites,
                }
            })
            .collect()
    }

    fn rebuild(&mut self, cx: &mut Context<Self>) {
        let selected = self.rows.get(self.selected).and_then(row_id);
        let submenu = self
            .submenu
            .as_ref()
            .and_then(|submenu| self.rows.get(submenu.row))
            .and_then(row_id);
        let query = self.query.read(cx).text();
        let inputs = self.inputs(cx);
        self.rows = build_rows(&inputs, &query, &self.toggled);
        // The rows under a node: those after it, deeper than it.
        let rows = &self.rows;
        self.disclosure.rows_changed(|key| {
            let at = rows
                .iter()
                .position(|row| row.node().as_ref() == Some(key))?;
            let node = rows.get(at).filter(|row| row.expanded)?;
            let end = rows[at + 1..]
                .iter()
                .position(|row| row.depth <= node.depth)
                .map_or(rows.len(), |len| at + 1 + len);
            Some(at + 1..end)
        });
        if let Some(selected) = selected
            && let Some(index) = self
                .rows
                .iter()
                .position(|row| row_id(row).as_ref() == Some(&selected))
        {
            self.selected = index;
        }
        // The submenu stays with its branch; a branch that is gone takes its submenu along.
        match submenu.and_then(|id| {
            self.rows
                .iter()
                .position(|row| row_id(row).as_ref() == Some(&id))
        }) {
            Some(row) => {
                if let Some(submenu) = &mut self.submenu {
                    submenu.row = row;
                }
            }
            None => self.submenu = None,
        }
        self.clamp_selection();
        cx.notify();
    }

    fn query_changed(&mut self, cx: &mut Context<Self>) {
        self.submenu = None;
        self.rebuild(cx);
        self.select_initial(cx);
        self.scroll
            .scroll_to_item(self.selected, ScrollStrategy::Top);
        cx.notify();
    }

    /// The row to start from: with a query — the best branch, else "New Branch 'query'…" (actions
    /// are found by name too, but a query is mostly a branch); without one — the first action, as in
    /// JetBrains' popup.
    fn select_initial(&mut self, cx: &App) {
        let first = self.rows.iter().position(Row::selectable).unwrap_or(0);
        if self.query.read(cx).text().trim().is_empty() {
            self.selected = first;
            return;
        }
        // The best branch of all the repositories (on a tie, the first one listed).
        let best = self
            .rows
            .iter()
            .enumerate()
            .filter(|(_, row)| row.branch().is_some())
            .max_by(|(a, x), (b, y)| x.score.cmp(&y.score).then(b.cmp(a)))
            .map(|(index, _)| index);
        self.selected = best
            .or_else(|| {
                self.rows
                    .iter()
                    .position(|row| matches!(row.kind, RowKind::CreateNamed(_)))
            })
            .unwrap_or(first);
    }

    fn clamp_selection(&mut self) {
        if self.rows.is_empty() {
            self.selected = 0;
            return;
        }
        self.selected = self.selected.min(self.rows.len() - 1);
        if !self.rows[self.selected].selectable() {
            self.selected = self.rows.iter().position(Row::selectable).unwrap_or(0);
        }
    }

    fn select(&mut self, index: usize, cx: &mut Context<Self>) {
        if self.rows.is_empty() {
            return;
        }
        let index = index.min(self.rows.len() - 1);
        let strategy = if index < self.selected {
            ScrollStrategy::Top
        } else {
            ScrollStrategy::Bottom
        };
        self.selected = index;
        self.scroll.scroll_to_item(index, strategy);
        cx.notify();
    }

    /// The next selectable row in a direction, wrapping around; `page` rows at once.
    fn step(&mut self, forward: bool, page: bool, cx: &mut Context<Self>) {
        if let Some(submenu) = &mut self.submenu {
            let enabled: Vec<usize> = submenu.enabled().collect();
            if enabled.is_empty() {
                return;
            }
            let at = submenu
                .selected
                .and_then(|selected| enabled.iter().position(|index| *index == selected));
            let next = match (at, forward) {
                (None, true) => 0,
                (None, false) => enabled.len() - 1,
                (Some(at), true) => (at + 1) % enabled.len(),
                (Some(at), false) => (at + enabled.len() - 1) % enabled.len(),
            };
            submenu.selected = Some(enabled[next]);
            return cx.notify();
        }
        let selectable: Vec<usize> = (0..self.rows.len())
            .filter(|&index| self.rows[index].selectable())
            .collect();
        if selectable.is_empty() {
            return;
        }
        let at = selectable
            .iter()
            .position(|index| *index == self.selected)
            .unwrap_or(0);
        let next = if page {
            let jump = MAX_VISIBLE_ROWS - 1;
            if forward {
                (at + jump).min(selectable.len() - 1)
            } else {
                at.saturating_sub(jump)
            }
        } else if forward {
            (at + 1) % selectable.len()
        } else {
            (at + selectable.len() - 1) % selectable.len()
        };
        self.select(selectable[next], cx);
    }

    fn set_expanded(&mut self, key: NodeKey, expanded: bool, cx: &mut Context<Self>) {
        self.disclosure.toggled(key.clone(), expanded);
        if expanded == key.expanded_by_default() {
            self.toggled.remove(&key);
        } else {
            self.toggled.insert(key);
        }
        self.rebuild(cx);
    }

    /// →: a branch's actions; a closed node opens.
    fn expand(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.submenu.is_some() {
            return;
        }
        let Some(row) = self.rows.get(self.selected) else {
            return;
        };
        if row.branch().is_some() {
            return self.open_submenu(self.selected, true, window, cx);
        }
        if let Some(key) = row.node()
            && !row.expanded
            && self.query.read(cx).is_empty()
        {
            self.set_expanded(key, true, cx);
        }
    }

    /// ←: the submenu closes; an open node closes; inside a node — to the node.
    fn collapse(&mut self, cx: &mut Context<Self>) {
        if self.submenu.take().is_some() {
            return cx.notify();
        }
        let Some(row) = self.rows.get(self.selected) else {
            return;
        };
        if let Some(key) = row.node()
            && row.expanded
            && self.query.read(cx).is_empty()
        {
            return self.set_expanded(key, false, cx);
        }
        let depth = row.depth;
        if depth == 0 {
            return;
        }
        if let Some(parent) = (0..self.selected)
            .rev()
            .find(|&index| self.rows[index].depth < depth && self.rows[index].node().is_some())
        {
            self.select(parent, cx);
        }
    }

    /// ↵: a submenu item runs; an action runs; a branch shows its actions; a node opens or closes.
    fn confirm(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(submenu) = &self.submenu {
            if let Some(index) = submenu.selected {
                self.run_item(index, window, cx);
            }
            return;
        }
        let Some(row) = self.rows.get(self.selected).cloned() else {
            return;
        };
        match &row.kind {
            RowKind::Action(action) => self.run(action.action(), window, cx),
            RowKind::CreateNamed(name) => self.create_named(name.clone(), window, cx),
            RowKind::Branch(_) => self.open_submenu(self.selected, true, window, cx),
            _ => {
                if let Some(key) = row.node()
                    && self.query.read(cx).is_empty()
                {
                    self.set_expanded(key, !row.expanded, cx);
                }
            }
        }
    }

    /// "New Branch 'query'…": the New Branch dialog with the name filled in, from the current
    /// branch of the window's repository.
    fn create_named(&mut self, name: String, window: &mut Window, cx: &mut Context<Self>) {
        let Some(repo) = self.current_repo else {
            return;
        };
        let git = self.git.read(cx);
        let start = git
            .current_branch(repo)
            .unwrap_or_else(|| "HEAD".to_string());
        self.run(
            Box::new(crate::git::branch_dialogs::NewBranchNamed { repo, start, name }),
            window,
            cx,
        );
    }

    /// Space: the selected branch gets or loses its star; on another row, Space types a space.
    fn toggle_favorite(&mut self, cx: &mut Context<Self>) {
        let branch = self
            .rows
            .get(self.selected)
            .and_then(Row::branch)
            .filter(|_| self.submenu.is_none())
            .cloned();
        let Some(branch) = branch else {
            return cx.propagate();
        };
        self.git.update(cx, |git, cx| {
            git.toggle_favorite(branch.repo, &branch.name, cx)
        });
        self.rebuild(cx);
    }

    fn current_label(&self, repo: usize, cx: &App) -> String {
        let git = self.git.read(cx);
        git.repos()
            .get(repo)
            .and_then(|entry| entry.status.branch.label())
            .unwrap_or_else(|| "HEAD".to_string())
    }

    fn open_submenu(
        &mut self,
        index: usize,
        select_first: bool,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.show_submenu(index, select_first, cx);
    }

    /// The pointer came onto a row (`hovered`) or left it. A branch shows its actions after a
    /// short rest, as in JetBrains' popup; with a submenu open, another row takes over only after a
    /// longer one — the pointer may just be crossing it on the way into the submenu.
    fn hover_row(&mut self, index: usize, hovered: bool, cx: &mut Context<Self>) {
        let Some(row) = self.rows.get(index) else {
            return;
        };
        let id = row_id(row);
        if !hovered {
            if id.is_some() && self.hovered == id {
                self.hovered = None;
            }
            return;
        }
        if !row.selectable() {
            return;
        }
        self.hovered = id.clone();
        if self
            .submenu
            .as_ref()
            .is_some_and(|submenu| submenu.row == index)
        {
            // Back on the branch whose actions are open: nothing changes.
            self.hover_task = None;
            return;
        }
        let is_branch = row.branch().is_some();
        let delay = if self.submenu.is_some() {
            HOVER_SWITCH_DELAY
        } else {
            // Without a submenu the selection follows the pointer right away.
            self.selected = index;
            cx.notify();
            if !is_branch {
                self.hover_task = None;
                return;
            }
            HOVER_OPEN_DELAY
        };
        self.hover_task = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(delay).await;
            this.update(cx, |this, cx| {
                // Still resting on that row (found again: the list may have been rebuilt).
                let Some(index) = id
                    .as_ref()
                    .filter(|id| this.hovered.as_ref() == Some(*id))
                    .and_then(|id| {
                        this.rows
                            .iter()
                            .position(|row| row_id(row).as_ref() == Some(id))
                    })
                else {
                    return;
                };
                this.hover_task = None;
                if this.rows[index].branch().is_some() {
                    this.show_submenu(index, false, cx);
                } else {
                    this.submenu = None;
                    this.selected = index;
                    cx.notify();
                }
            })
            .ok();
        }));
    }

    /// The pointer reached the submenu: a switch it started on the way is called off.
    fn hover_submenu(&mut self, hovered: bool) {
        if hovered {
            self.hover_task = None;
            self.hovered = None;
        }
    }

    fn show_submenu(&mut self, index: usize, select_first: bool, cx: &mut Context<Self>) {
        let Some(branch) = self.rows.get(index).and_then(Row::branch) else {
            return;
        };
        let current = self.current_label(branch.repo, cx);
        let items = submenu_items(branch, &current);
        let selected = select_first
            .then(|| items.iter().position(Option::is_some))
            .flatten();
        self.selected = index;
        self.submenu = Some(Submenu {
            row: index,
            items,
            selected,
        });
        cx.notify();
    }

    fn run_item(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let action = self
            .submenu
            .as_ref()
            .and_then(|submenu| submenu.items.get(index))
            .and_then(|item| item.as_ref())
            .map(|item| item.action.boxed_clone());
        if let Some(action) = action {
            self.run(action, window, cx);
        }
    }

    /// Runs an action: the popup closes, focus goes back to where it was, and the action is
    /// dispatched there (the window handles it).
    fn run(&mut self, action: Box<dyn Action>, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(focus) = &self.previous_focus {
            window.focus(focus);
        }
        cx.emit(DismissEvent);
        window.dispatch_action(action, cx);
    }

    fn click_row(
        &mut self,
        index: usize,
        event: &ClickEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(row) = self.rows.get(index).cloned() else {
            return;
        };
        if !row.selectable() {
            return;
        }
        self.selected = index;
        match &row.kind {
            RowKind::Action(action) => self.run(action.action(), window, cx),
            RowKind::CreateNamed(name) => self.create_named(name.clone(), window, cx),
            RowKind::Branch(branch) => {
                // A double click checks the branch out, as JetBrains' popup does.
                if event.click_count() >= 2 && !branch.current {
                    let action = git::CheckoutRef {
                        repo: branch.repo,
                        name: branch.name.clone(),
                        kind: branch.kind,
                    };
                    return self.run(Box::new(action), window, cx);
                }
                // A click shows the actions at once (hovering does it after a pause); a click on
                // the branch whose actions are open keeps them.
                self.hover_task = None;
                if self
                    .submenu
                    .as_ref()
                    .is_none_or(|submenu| submenu.row != index)
                {
                    self.open_submenu(index, false, window, cx);
                }
            }
            _ => {
                self.submenu = None;
                if let Some(key) = row.node()
                    && self.query.read(cx).is_empty()
                {
                    self.set_expanded(key, !row.expanded, cx);
                }
                cx.notify();
            }
        }
    }

    // --- Rendering ---

    fn render_row(&self, index: usize, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let ui = Theme::ui(cx);
        let Some(row) = self.rows.get(index) else {
            return div().into_any_element();
        };
        let selected = index == self.selected && row.selectable();
        let submenu_here = self
            .submenu
            .as_ref()
            .is_some_and(|submenu| submenu.row == index);
        // A node the user opened or closed: its chevron turns (`crate::base::motion`).
        let openness = row.node().map_or(0., |key| {
            self.disclosure.chevron(&key, row.expanded, window)
        });
        let chevron = || {
            div()
                .flex_none()
                .w(px(CHEVRON_WIDTH))
                .flex()
                .justify_center()
                .child(crate::base::icons::chevron(openness, ui.dim).size(px(12.)))
        };
        let spacer = || div().flex_none().w(px(CHEVRON_WIDTH));
        let label = |row: &Row, color| {
            div()
                .min_w_0()
                .truncate()
                .text_color(color)
                .child(highlighted_text(
                    row.label.clone(),
                    &row.positions,
                    ui.match_text,
                ))
        };
        let content: AnyElement = match &row.kind {
            RowKind::Action(action) => {
                let keys = self.keys_for(action.action().as_ref(), window, cx);
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .flex_1()
                    .min_w_0()
                    .child(icon(action.icon(), ui.text_muted).size(px(14.)))
                    .child(label(row, ui.foreground).flex_1())
                    .children(keys.map(|keys| ui::keys(&keys, ui)))
                    .into_any_element()
            }
            RowKind::CreateNamed(_) => div()
                .flex()
                .items_center()
                .gap_2()
                .flex_1()
                .min_w_0()
                .child(icon(IconName::Plus, ui.accent_text).size(px(14.)))
                .child(label(row, ui.accent_text))
                .into_any_element(),
            RowKind::Repo { branch, .. } => div()
                .flex()
                .items_center()
                .gap_1p5()
                .flex_1()
                .min_w_0()
                .child(chevron())
                .child(folder_icon(row.expanded, &ui).render().size(px(14.)))
                .child(label(row, ui.foreground).font_weight(FontWeight::SEMIBOLD))
                .children(branch.clone().map(|branch| {
                    div()
                        .flex_none()
                        .text_size(px(theme::TEXT_SM))
                        .text_color(ui.violet)
                        .child(branch)
                }))
                .into_any_element(),
            RowKind::Section { count, .. } => div()
                .flex()
                .items_center()
                .gap_1p5()
                .flex_1()
                .min_w_0()
                .child(chevron())
                .child(ui::section_label(row.label.clone(), ui))
                .child(
                    div()
                        .text_size(px(theme::TEXT_XS))
                        .text_color(ui.dim)
                        .child(count.to_string()),
                )
                .into_any_element(),
            RowKind::Folder { .. } => div()
                .flex()
                .items_center()
                .gap_1p5()
                .flex_1()
                .min_w_0()
                .child(chevron())
                .child(folder_icon(row.expanded, &ui).render().size(px(14.)))
                .child(label(row, ui.foreground))
                .into_any_element(),
            RowKind::Branch(branch) => {
                let star = self.render_star(index, branch, ui, cx);
                let name_color = if branch.current {
                    ui.accent_text
                } else {
                    ui.foreground
                };
                let counter = |glyph: IconName, count: u32, color| {
                    div()
                        .flex_none()
                        .flex()
                        .items_center()
                        .gap(px(1.))
                        .text_size(px(theme::TEXT_SM))
                        .text_color(color)
                        .child(icon(glyph, color).size(px(10.)))
                        .child(count.to_string())
                };
                div()
                    .flex()
                    .items_center()
                    .gap_1p5()
                    .flex_1()
                    .min_w_0()
                    .child(spacer())
                    .child(star)
                    .child(label(row, name_color).when(branch.current, |name| {
                        name.font_weight(FontWeight::SEMIBOLD)
                    }))
                    .child(div().flex_1())
                    .when(branch.behind > 0, |row| {
                        row.child(counter(IconName::ArrowDown, branch.behind, ui.vcs_modified))
                    })
                    .when(branch.ahead > 0, |row| {
                        row.child(counter(IconName::ArrowUp, branch.ahead, ui.vcs_added))
                    })
                    .child(
                        icon(
                            IconName::ChevronRight,
                            if submenu_here || selected {
                                ui.text_muted
                            } else {
                                ui.dim
                            },
                        )
                        .size(px(12.)),
                    )
                    .into_any_element()
            }
            RowKind::Note(text) => div()
                .flex_1()
                .text_color(ui.dim)
                .child(text.clone())
                .into_any_element(),
        };
        // The rows of a node the user opened unfold (`crate::base::motion`).
        let unfold = self.disclosure.unfold(index, window);
        div()
            .w_full()
            .h(px(ROW_HEIGHT))
            .px(px(LIST_INSET))
            .map(|row| motion::unfold_style(row, unfold))
            .child(
                div()
                    .id(("branch-row", index))
                    .size_full()
                    .flex()
                    .items_center()
                    .pl(px(ROW_PADDING + row.depth as f32 * INDENT))
                    .pr_2()
                    .rounded(px(RADIUS_SM))
                    .whitespace_nowrap()
                    .when(row.selectable(), |inner| inner.cursor_pointer())
                    .map(|inner| {
                        if selected || submenu_here {
                            inner.bg(ui.list_selected)
                        } else if row.selectable() {
                            inner.hover(move |style| style.bg(ui.hover))
                        } else {
                            inner
                        }
                    })
                    .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
                        this.hover_row(index, *hovered, cx)
                    }))
                    .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                        this.click_row(index, event, window, cx)
                    }))
                    .child(content),
            )
            .into_any_element()
    }

    /// A branch's star: filled for a favorite; otherwise the branch (or tag) glyph, which a click
    /// turns into a favorite.
    fn render_star(
        &self,
        index: usize,
        branch: &BranchRow,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let (glyph, color) = match (branch.favorite, branch.kind) {
            (true, _) => (IconName::StarFilled, ui.amber),
            (false, RefKind::Tag) => (IconName::Tag, ui.dim),
            (false, _) => (IconName::Branch, ui.dim),
        };
        let tooltip = if branch.favorite {
            tr("Remove from Favorites")
        } else {
            tr("Add to Favorites")
        };
        let (repo, name) = (branch.repo, branch.name.clone());
        div()
            .id(("branch-star", index))
            .flex_none()
            .size(px(18.))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(ui::RADIUS_XS))
            .hover(move |style| style.bg(ui.hover))
            .tooltip(ui::tooltip(tooltip, None))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                cx.stop_propagation();
                this.git
                    .update(cx, |git, cx| git.toggle_favorite(repo, &name, cx));
                this.rebuild(cx);
            }))
            .child(icon(glyph, color).size(px(13.)))
    }

    /// The keys of the footer, for what is selected.
    fn hints(&self) -> Vec<(&'static str, &'static str)> {
        if self.submenu.is_some() {
            return vec![("↵", tr("run")), ("←", tr("back")), ("esc", tr("close"))];
        }
        match self.rows.get(self.selected) {
            Some(row) if row.branch().is_some() => vec![
                ("→", tr("actions")),
                ("␣", tr("favorite")),
                ("esc", tr("close")),
            ],
            _ => vec![
                ("↑↓", tr("navigate")),
                ("↵", tr("open")),
                ("esc", tr("close")),
            ],
        }
    }

    /// An action's shortcut where the popup was opened from.
    fn keys_for(&self, action: &dyn Action, window: &Window, cx: &App) -> Option<SharedString> {
        match &self.previous_focus {
            Some(focus) => ui::shortcut_in(action, focus, window, cx),
            None => ui::shortcut_for(action, cx),
        }
    }

    fn render_submenu(&self, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let submenu = self.submenu.as_ref()?;
        let ui = Theme::ui(cx);
        // Level with the row: its place in the list, scrolled.
        let scroll = self.scroll.0.borrow().base_handle.offset().y;
        let row_top = HEADER_HEIGHT + 1. + LIST_INSET + submenu.row as f32 * ROW_HEIGHT;
        let top = (px(row_top - SUBMENU_PADDING) + scroll).max(px(0.));
        let last = submenu.items.len().saturating_sub(1);
        let items: Vec<AnyElement> = submenu
            .items
            .iter()
            .enumerate()
            .map(|(index, item)| match item {
                None if index == last => div().into_any_element(),
                None => ui::divider(ui).mx_1p5().my_1().into_any_element(),
                Some(item) => {
                    let selected = submenu.selected == Some(index);
                    div()
                        .id(("branch-action", index))
                        .h(px(ROW_HEIGHT))
                        .px_2p5()
                        .flex()
                        .items_center()
                        .rounded(px(RADIUS_SM))
                        .whitespace_nowrap()
                        .cursor_pointer()
                        .when(selected, |row| row.bg(ui.list_selected))
                        .when(!selected, |row| row.hover(move |style| style.bg(ui.hover)))
                        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                            this.run_item(index, window, cx)
                        }))
                        .child(item.label.clone())
                        .into_any_element()
                }
            })
            .collect();
        let panel = crate::base::popup::panel(ui)
            .id("branch-submenu")
            .on_hover(cx.listener(|this, hovered: &bool, _, _| this.hover_submenu(*hovered)))
            .min_w(px(SUBMENU_MIN_WIDTH))
            .p(px(SUBMENU_PADDING))
            .flex()
            .flex_col()
            // A click inside doesn't reach the list behind it.
            .on_mouse_down(MouseButton::Left, |_: &MouseDownEvent, _, cx| {
                cx.stop_propagation()
            })
            .children(items);
        // Its width as it is laid out: the frame it opens it is measured unseen, taking no input;
        // the next one it grows right where it stays, on the side that has room.
        let row = submenu.row;
        let placement = self.placement.clone();
        let measured = div().on_children_prepainted(move |children, _, _| {
            if let Some(bounds) = children.first() {
                placement.submenu.set(Some((row, bounds.size.width)));
            }
        });
        let width = self
            .placement
            .submenu
            .get()
            .filter(|(drawn, _)| *drawn == row)
            .map(|(_, width)| width);
        let (Some(width), Some(popup)) = (width, self.placement.popup.get()) else {
            window.request_animation_frame();
            return Some(
                motion::inert(
                    measured
                        .absolute()
                        .top(top)
                        .left_0()
                        .invisible()
                        .child(panel),
                )
                .into_any_element(),
            );
        };
        let room = window.viewport_size().width - px(ui::GAP + SUBMENU_GAP) - popup.right();
        let fits = width <= room;
        // It grows out of its row's edge (its top corner, level with the row); another row's
        // submenu grows anew.
        let panel = motion::Appear::pop(if fits { (0., 0.) } else { (1., 0.) })
            .apply(("branch-submenu-pop", row), measured.child(panel));
        Some(if fits {
            div().mt(top).child(panel).into_any_element()
        } else {
            div()
                .absolute()
                .top(top)
                .right(px(LIST_INSET))
                .child(panel)
                .into_any_element()
        })
    }

    fn render_empty(&self, cx: &App) -> Option<impl IntoElement + use<>> {
        let ui = Theme::ui(cx);
        let git = self.git.read(cx);
        let (glyph, title, hint) = if git.is_discovering() {
            (IconName::Refresh, tr("Looking for repositories…"), None)
        } else if git.repos().is_empty() {
            (
                IconName::Branch,
                tr("No Git repository"),
                Some(SharedString::from(trf(
                    "Open a folder with a repository: {0}",
                    &[&crate::base::keymap::shortcut("workspace::Open", "cmd-o")],
                ))),
            )
        } else {
            return None;
        };
        Some(
            div()
                .h(px(ROW_HEIGHT * 3.))
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap_1()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .text_color(ui.text_muted)
                        .child(icon(glyph, ui.dim).size(px(14.)))
                        .child(title),
                )
                .children(hint.map(|hint| {
                    div()
                        .text_size(px(theme::TEXT_SM))
                        .text_color(ui.dim)
                        .child(hint)
                })),
        )
    }
}

impl Focusable for BranchesPopup {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.query.focus_handle(cx)
    }
}

impl Render for BranchesPopup {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ui = Theme::ui(cx);
        self.clamp_selection();
        let count = self.rows.len();
        let list = match self.render_empty(cx) {
            Some(empty) => empty.into_any_element(),
            None => {
                let height = ROW_HEIGHT * count.clamp(1, MAX_VISIBLE_ROWS) as f32;
                uniform_list(
                    "branch-rows",
                    count,
                    cx.processor(|this, range: Range<usize>, window, cx| {
                        range
                            .map(|index| this.render_row(index, window, cx))
                            .collect::<Vec<_>>()
                    }),
                )
                .track_scroll(self.scroll.clone())
                .h(px(height))
                .into_any_element()
            }
        };
        let activity = self.git.read(cx).activity().cloned();
        let fetch_keys = ui::shortcut_for(&git::Fetch, cx);
        let popover = ui::popover(ui)
            .w(px(WIDTH))
            .flex()
            .flex_col()
            .child(
                div()
                    .flex_none()
                    .h(px(HEADER_HEIGHT))
                    .pl_4()
                    .pr_2()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(icon(IconName::Search, ui.text_muted))
                    .child(div().flex_1().min_w_0().child(self.query.clone()))
                    .child(
                        ui::icon_button("branches-fetch", IconName::Refresh, ui)
                            .tooltip(ui::tooltip(tr("Fetch"), fetch_keys))
                            .on_click(|_, window, cx| {
                                window.dispatch_action(Box::new(git::Fetch), cx)
                            }),
                    ),
            )
            .child(ui::divider(ui))
            .child(div().py(px(LIST_INSET)).child(list))
            .child(ui::divider(ui))
            .child(
                div()
                    .flex_none()
                    .h(px(FOOTER_HEIGHT))
                    .px_4()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .text_size(px(theme::TEXT_SM))
                    .text_color(ui.dim)
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .children(activity.map(|activity| activity.to_string())),
                    )
                    .child(ui::hint_bar(&self.hints(), ui)),
            );
        let placement = self.placement.clone();
        div()
            .key_context("BranchesPopup")
            .relative()
            .flex()
            .items_start()
            .gap(px(SUBMENU_GAP))
            .on_children_prepainted(move |children, _, _| {
                placement.popup.set(children.first().copied())
            })
            .font_family(theme::UI_FONT)
            .text_size(px(theme::TEXT_MD))
            .text_color(ui.foreground)
            .on_action(cx.listener(|this, _: &SelectNext, _, cx| this.step(true, false, cx)))
            .on_action(cx.listener(|this, _: &SelectPrevious, _, cx| this.step(false, false, cx)))
            .on_action(cx.listener(|this, _: &SelectNextPage, _, cx| this.step(true, true, cx)))
            .on_action(
                cx.listener(|this, _: &SelectPreviousPage, _, cx| this.step(false, true, cx)),
            )
            .on_action(cx.listener(|this, _: &Expand, window, cx| this.expand(window, cx)))
            .on_action(cx.listener(|this, _: &Collapse, _, cx| this.collapse(cx)))
            .on_action(cx.listener(|this, _: &Confirm, window, cx| this.confirm(window, cx)))
            .on_action(cx.listener(|this, _: &ToggleFavorite, _, cx| this.toggle_favorite(cx)))
            .on_action(cx.listener(|this, _: &Dismiss, _, cx| {
                if this.submenu.take().is_some() {
                    return cx.notify();
                }
                cx.emit(DismissEvent)
            }))
            .child(popover)
            .children(self.render_submenu(window, cx))
    }
}
