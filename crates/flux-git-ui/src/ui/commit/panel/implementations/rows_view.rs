//! The drawing of the list: its rows, the operations in progress over it, what is said when it is empty.

use gpui::prelude::*;
use gpui::{
    AnyElement, App, ClickEvent, Context, MouseButton, MouseDownEvent, SharedString, Window, div,
    px,
};

use crate::model::commit::panel::{GroupKind, Row, RowKind, row_id};
use crate::model::operation::Banner;
use crate::ui::commit::panel::{CommitPanel, ROW_INSET};
use crate::ui::rows::{self, FileLine, GroupLine, RowLook};
use flux_base::components as ui;
use flux_base::i18n::{tr, trf};
use flux_base::icons::{self, IconName, folder_icon, icon};
use flux_base::motion::{self, Appear, unfold_style};
use flux_base::theme::{Theme, UiColors};
use flux_git::FileStatus;

/// How many rows stand in for the list while the status is read.
const READING_ROWS: usize = 9;

impl CommitPanel {
    /// A banner per repository in the middle of an operation: what is going on ("Rebasing … 2 of 5"), its conflicts,
    /// and its buttons.
    pub(in crate::ui::commit::panel) fn render_banners(
        &self,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let ui = Theme::ui(cx);
        let git = self.git.read(cx);
        let several = git.repos().len() > 1;
        let mut banners = Vec::new();
        for repo in git.repos_in_progress() {
            let refs = git.refs(repo);
            let current = git
                .repos()
                .get(repo)
                .and_then(|entry| entry.status.branch.label())
                .unwrap_or_else(|| tr("HEAD").to_string());
            let conflicts = self
                .changes
                .iter()
                .filter(|change| change.repo == repo && change.status == FileStatus::Conflicted)
                .count();
            let Some(mut banner) = Banner::new(&git.operation(repo), &current, conflicts, |oid| {
                refs.name_of(oid).map(str::to_string)
            }) else {
                continue;
            };
            if several {
                banner.title = format!("{} · {}", git.repo_name(repo), banner.title);
            }
            banners.push(
                rows::banner(repo, &banner, ui)
                    .flex_none()
                    .mx_2()
                    .mt(px(2.))
                    .mb(px(7.))
                    .into_any_element(),
            );
        }
        banners
    }

    /// The checkbox of a row; `None` — conflicted files can't be checked.
    fn row_check(&self, row: &Row, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.row_checkable(row) {
            return None;
        }
        let ui = Theme::ui(cx);
        let key = row.key.clone();
        Some(
            ui::checkbox(("commit-check", row_id(&key)), self.row_state(row, cx), ui)
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    window.focus(&this.focus_handle);
                    this.toggle_row(&key, cx);
                    cx.stop_propagation();
                }))
                .into_any_element(),
        )
    }

    /// The icon, the name and the quiet words of a node.
    fn node(
        &self,
        kind: &RowKind,
        expanded: bool,
        ui: UiColors,
        cx: &App,
    ) -> (Option<AnyElement>, String, Option<String>) {
        match kind {
            RowKind::Repo { name, branch } => (
                Some(glyph(IconName::Branch, ui.violet)),
                name.clone(),
                branch.clone(),
            ),
            // An agent's changelist: its session's title with the agent's mark.
            RowKind::Group(GroupKind::Claude(session)) => {
                let (agent_id, agent_name) = self
                    .claude_groups
                    .agent(*session)
                    .unwrap_or(("claude", "Claude"));
                let mark = match flux_base::agent_registry::descriptor(agent_id, cx) {
                    Some(agent) => icons::agent_brand_icon(&agent, 15., ui).into_any_element(),
                    None => glyph(IconName::Agents, ui.accent_text),
                };
                let title = self
                    .claude_groups
                    .title(*session)
                    .filter(|title| !title.is_empty())
                    .unwrap_or(agent_name);
                (Some(mark), title.to_string(), None)
            }
            RowKind::Group(GroupKind::Conflicts) => (
                Some(glyph(IconName::Warning, ui.vcs_conflict)),
                GroupKind::Conflicts.label().to_string(),
                None,
            ),
            RowKind::Group(group) => (None, group.label().to_string(), None),
            RowKind::Dir { label } => (
                Some(
                    folder_icon(expanded, &ui)
                        .render()
                        .size(px(15.))
                        .flex_none()
                        .into_any_element(),
                ),
                label.clone(),
                None,
            ),
            RowKind::File { name, .. } => (None, name.clone(), None),
        }
    }

    pub(in crate::ui::commit::panel) fn render_row(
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
        let look = RowLook {
            selected: self.selected.as_ref() == Some(&row.key),
            focused,
        };
        let key = row.key.clone();
        let (click, secondary) = (key.clone(), key.clone());
        let check = self.row_check(row, cx);
        let frame = rows::row(("commit-row", row_id(&key)), look, ui, cx)
            .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                this.click_row(click.clone(), event.click_count(), window, cx)
            }))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    this.secondary_click(Some(secondary.clone()), event.position, window, cx)
                }),
            );
        let body = match &row.kind {
            RowKind::File { name, detail } => {
                let line = FileLine {
                    name: name.clone().into(),
                    dir: detail.clone().map(SharedString::from),
                    status: self.changes[row.files[0]].status,
                    indent: row.depth,
                    check,
                    stats: None,
                };
                rows::file(frame, line, ui)
            }
            kind => {
                let (icon, name, detail) = self.node(kind, row.expanded, ui, cx);
                let line = GroupLine {
                    name: name.into(),
                    count: Some(row.files.len()),
                    detail: detail.map(SharedString::from),
                    strong: !matches!(kind, RowKind::Dir { .. }),
                    icon,
                    openness: self.disclosure.chevron(&row.key, row.expanded, window),
                    check,
                    indent: row.depth,
                };
                rows::group(frame, line, ui)
            }
        };
        let arrived = self
            .arrivals
            .get(&key)
            .map_or(1., |since| motion::animate(*since, motion::SMOOTH, window));
        let unfold = self.disclosure.unfold(index, window).min(arrived);
        let outer = div()
            .h(px(rows::row_height(cx)))
            .w_full()
            .px(px(ROW_INSET))
            .child(body);
        unfold_style(outer, unfold).into_any_element()
    }

    /// The status is still being read: rows in the making.
    fn render_reading(&self, cx: &App) -> AnyElement {
        let ui = Theme::ui(cx);
        let height = rows::row_height(cx);
        div()
            .id("commit-reading")
            .size_full()
            .overflow_hidden()
            .px(px(ROW_INSET + 8.))
            .children((0..READING_ROWS).map(|row| {
                div()
                    .h(px(height))
                    .flex()
                    .items_center()
                    .when(row % 4 != 0, |row| row.pl(px(20.)))
                    .child(ui::skeleton(90. + ((row * 47) % 90) as f32, ui))
            }))
            .into_any_element()
    }

    /// No changes, no repository, or the status is still being read: it fades in (each of them).
    pub(in crate::ui::commit::panel) fn render_empty(&self, cx: &App) -> AnyElement {
        let ui = Theme::ui(cx);
        let git = self.git.read(cx);
        if git.is_discovering() || (!git.repos().is_empty() && !self.status_loaded(cx)) {
            return self.render_reading(cx);
        }
        let (id, state) = if git.repos().is_empty() {
            let open = flux_base::keymap::shortcut("workspace::Open", "cmd-o");
            let hint = trf("Open a folder with a repository: {0}", &[&open]);
            let title = tr("No Git repository");
            (1usize, ui::empty_state(IconName::Branch, title, hint, ui))
        } else {
            let hint = tr("Edits to the project's files show up here");
            let title = tr("No changes");
            (2, ui::empty_state(IconName::CheckCircle, title, hint, ui))
        };
        Appear::fade().apply(("commit-empty", id), state.size_full())
    }
}

fn glyph(name: IconName, color: gpui::Hsla) -> AnyElement {
    icon(name, color)
        .size(px(15.))
        .flex_none()
        .into_any_element()
}
