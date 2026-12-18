use std::collections::HashSet;
use std::hash::{Hash, Hasher};
use std::path::PathBuf;
use std::time::{Duration, Instant};

use flux_git::{CommitDetails, FileChange, FileStatus, GitError};
use gpui::prelude::*;
use gpui::{
    App, ClickEvent, ClipboardItem, Context, Entity, FocusHandle, Focusable, FontWeight,
    InteractiveElement, IntoElement, ParentElement, Render, ScrollHandle, SharedString,
    StatefulInteractiveElement, Styled, Window, div, px,
};

use crate::base::components::{self as ui, RADIUS_SM};
use crate::base::icons::{self, IconName, file_icon, folder_icon, icon};
use crate::base::motion::{self, Appear, Disclosure};
use crate::base::theme::{self, Theme, UiColors};
use crate::editor::diff_view::DiffSide;
use crate::git::log::selected_bg;
use crate::git::log_actions::OpenCommitFile;
use crate::git::ui::commit::details::{
    ChangedFile, Collapse, CollapseAll, CommitDetailsView, Details, EMPTY_TREE, Expand, ExpandAll,
    JumpToSource, Loaded, Row, SelectNext, SelectPrevious, ShowDiff, ToggleTree, children_rows,
    format_time, row_depth, tree_rows,
};
use crate::git::{self, GitStore};
use crate::i18n::{tr, trf, trn};

const ROW_HEIGHT: f32 = 24.;

const INDENT: f32 = 14.;

/// Commits shown for less than this before the next one comes are being stepped through (the keys
/// repeating): the next one replaces them at once, without the fade.
const STEPPING: Duration = Duration::from_millis(400);

/// "Reading…" fades in only after this: a quick reading shows nothing in between.
const READING_DELAY: Duration = Duration::from_millis(250);

impl CommitDetailsView {
    pub fn new(git: Entity<GitStore>, _window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            git,
            focus_handle: cx.focus_handle(),
            scroll: ScrollHandle::new(),
            shown: None,
            requested: None,
            loaded: Loaded::Reading,
            arrived: None,
            branches: None,
            generation: 0,
            tree: true,
            collapsed: HashSet::new(),
            rows: Vec::new(),
            selected: None,
            disclosure: Disclosure::default(),
        }
    }

    /// Shows the commits selected in the log (newest first): one — in full; several — their files
    /// together; none — a hint. `path` — a file's history: that file (relative) is selected. What
    /// was shown stays until the new commits' details are read.
    pub fn show(
        &mut self,
        repo: usize,
        oids: Vec<String>,
        path: Option<String>,
        cx: &mut Context<Self>,
    ) {
        let requested = Some((repo, oids.clone(), path.clone()));
        if self.requested == requested {
            return;
        }
        self.requested = requested;
        self.generation += 1;
        if oids.is_empty() {
            self.shown = self.requested.clone();
            self.loaded = Loaded::Reading;
            self.arrived = None;
            self.branches = None;
            self.rows.clear();
            self.selected = None;
            self.disclosure = Disclosure::default();
            cx.notify();
            return;
        }
        let generation = self.generation;
        let read = self
            .git
            .update(cx, |git, cx| git.commits_details(repo, oids, cx));
        cx.spawn(async move |this, cx| {
            let result = read.await;
            this.update(cx, |this, cx| {
                if this.generation == generation {
                    this.details_read(result, path.as_deref(), cx);
                }
            })
            .ok();
        })
        .detach();
        // After "Select a commit": "Reading…".
        cx.notify();
    }

    /// The details of the selection asked for last were read: they replace what was shown.
    fn details_read(
        &mut self,
        result: Result<Details, GitError>,
        path: Option<&str>,
        cx: &mut Context<Self>,
    ) {
        let stepping = self.arrived.is_some_and(|(at, _)| at.elapsed() < STEPPING);
        self.arrived = Some((Instant::now(), !stepping));
        self.shown = self.requested.clone();
        self.branches = None;
        self.loaded = match result {
            Ok((commits, files)) => Loaded::Ready { commits, files },
            Err(error) => Loaded::Failed(error.to_string()),
        };
        // A new tree just appears.
        self.disclosure = Disclosure::default();
        self.rebuild();
        self.selected = self.initial_selection(path);
        self.read_branches(cx);
        cx.notify();
    }

    /// "In N branches" of a single commit: read after the rest (it may take a while).
    fn read_branches(&mut self, cx: &mut Context<Self>) {
        let (Some((repo, oids, _)), Loaded::Ready { .. }) = (&self.shown, &self.loaded) else {
            return;
        };
        let [oid] = oids.as_slice() else {
            return;
        };
        let (repo, oid) = (*repo, oid.clone());
        let generation = self.generation;
        let read = self.git.update(cx, |git, cx| {
            git.read(repo, cx, move |repo| {
                flux_git::log::branches_containing(repo, &oid)
            })
        });
        cx.spawn(async move |this, cx| {
            let result = read.await;
            this.update(cx, |this, cx| {
                if this.generation == generation {
                    this.branches = Some(result.map_err(|error| error.to_string()));
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    fn files(&self) -> &[ChangedFile] {
        match &self.loaded {
            Loaded::Ready { files, .. } => files,
            _ => &[],
        }
    }

    fn rebuild(&mut self) {
        let paths: Vec<&str> = self
            .files()
            .iter()
            .map(|f| f.change.path.as_str())
            .collect();
        self.rows = if self.tree {
            tree_rows(&paths, &self.collapsed)
        } else {
            (0..paths.len())
                .map(|index| Row::File { index, depth: 0 })
                .collect()
        };
        let rows = &self.rows;
        self.disclosure.rows_changed(|dir| children_rows(rows, dir));
    }

    /// The row of the history's file, else the first file.
    fn initial_selection(&self, path: Option<&str>) -> Option<usize> {
        let files = self.files();
        let wanted = path.and_then(|path| files.iter().position(|f| f.change.path == path));
        let first = self
            .rows
            .iter()
            .position(|row| matches!(row, Row::File { .. }));
        wanted
            .and_then(|index| {
                self.rows.iter().position(|row| {
                    *row == Row::File {
                        index,
                        depth: row_depth(row),
                    }
                })
            })
            .or(first)
    }

    fn move_selection(&mut self, step: isize, cx: &mut Context<Self>) {
        if self.rows.is_empty() {
            return;
        }
        let at = match self.selected {
            Some(at) => (at as isize + step).clamp(0, self.rows.len() as isize - 1) as usize,
            None => 0,
        };
        self.selected = Some(at);
        self.scroll.scroll_to_item(at);
        cx.notify();
    }

    fn set_expanded(&mut self, expanded: bool, cx: &mut Context<Self>) {
        let Some(Row::Dir { path, .. }) = self.selected.and_then(|at| self.rows.get(at)).cloned()
        else {
            // On a file, ← goes to its directory.
            if !expanded && let Some(at) = self.selected {
                let depth = row_depth(&self.rows[at]);
                if let Some(parent) = (0..at).rev().find(|&i| row_depth(&self.rows[i]) < depth) {
                    self.selected = Some(parent);
                    cx.notify();
                }
            }
            return;
        };
        let changed = if expanded {
            self.collapsed.remove(&path)
        } else {
            self.collapsed.insert(path.clone())
        };
        if changed {
            self.disclosure.toggled(path, expanded);
        }
        self.rebuild();
        cx.notify();
    }

    fn toggle_dir(&mut self, path: &str, cx: &mut Context<Self>) {
        let open = self.collapsed.remove(path);
        if !open {
            self.collapsed.insert(path.to_string());
        }
        self.disclosure.toggled(path.to_string(), open);
        self.rebuild();
        cx.notify();
    }

    fn set_all(&mut self, expanded: bool, cx: &mut Context<Self>) {
        self.collapsed.clear();
        if !expanded {
            let paths: Vec<&str> = self
                .files()
                .iter()
                .map(|f| f.change.path.as_str())
                .collect();
            self.collapsed = tree_rows(&paths, &HashSet::new())
                .into_iter()
                .filter_map(|row| match row {
                    Row::Dir { path, .. } => Some(path),
                    Row::File { .. } => None,
                })
                .collect();
        }
        self.rebuild();
        self.selected = self
            .selected
            .map(|at| at.min(self.rows.len().saturating_sub(1)));
        cx.notify();
    }

    fn selected_file(&self) -> Option<ChangedFile> {
        match self.selected.and_then(|at| self.rows.get(at))? {
            Row::File { index, .. } => self.files().get(*index).cloned(),
            Row::Dir { .. } => None,
        }
    }

    fn open_diff(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(file) = self.selected_file() else {
            return self.set_expanded(true, cx);
        };
        let Some((repo, _, _)) = &self.shown else {
            return;
        };
        let repo = *repo;
        let Some(path) = self.absolute(repo, &file.change.path, cx) else {
            return;
        };
        let (left, right) = diff_sides(&file);
        window.dispatch_action(
            Box::new(git::OpenCompareDiff {
                repo,
                path,
                left,
                right,
            }),
            cx,
        );
    }

    fn jump_to_source(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(file), Some((repo, _, _))) = (self.selected_file(), &self.shown) else {
            return;
        };
        if let Some(path) = self.absolute(*repo, &file.change.path, cx) {
            window.dispatch_action(Box::new(OpenCommitFile { path }), cx);
        }
    }

    fn absolute(&self, repo: usize, relative: &str, cx: &App) -> Option<PathBuf> {
        let git = self.git.read(cx);
        Some(git.repos().get(repo)?.repo.absolute(relative))
    }

    fn select_row(
        &mut self,
        at: usize,
        event: &ClickEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        window.focus(&self.focus_handle);
        self.selected = Some(at);
        cx.notify();
        match self.rows.get(at).cloned() {
            Some(Row::Dir { path, .. }) if event.click_count() == 2 => self.toggle_dir(&path, cx),
            Some(Row::File { .. }) if event.click_count() == 2 => self.open_diff(window, cx),
            _ => {}
        }
    }
}

/// The sides of a file's diff: the file before (its old path after a rename) and after.
fn diff_sides(file: &ChangedFile) -> (DiffSide, DiffSide) {
    let short = |rev: &str| -> String {
        if rev == EMPTY_TREE {
            tr("Empty").to_string()
        } else {
            rev.chars().take(8).collect()
        }
    };
    let left_path = file
        .change
        .orig_path
        .clone()
        .unwrap_or_else(|| file.change.path.clone());
    (
        DiffSide::Revision {
            rev: file.from.clone(),
            path: left_path,
            label: short(&file.from),
        },
        DiffSide::Revision {
            rev: file.to.clone(),
            path: file.change.path.clone(),
            label: short(&file.to),
        },
    )
}

impl Focusable for CommitDetailsView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl CommitDetailsView {
    fn render_toolbar(&self, count: usize, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let ui = Theme::ui(cx);
        div()
            .flex_none()
            .h(px(32.))
            .px_2()
            .flex()
            .items_center()
            .gap_1()
            .child(ui::section_label(tr("Changed files"), ui))
            .child(
                div()
                    .text_size(px(theme::TEXT_XS))
                    .text_color(ui.dim)
                    .child(count.to_string()),
            )
            .child(div().flex_1())
            .child(
                ui::toggle_button("details-tree", IconName::Folder, self.tree, ui)
                    .tooltip(ui::tooltip(tr("Group by Directory"), None))
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_tree(cx))),
            )
            .child(
                ui::icon_button("details-expand", IconName::ExpandAll, ui)
                    .tooltip(ui::tooltip(tr("Expand All"), None))
                    .on_click(cx.listener(|this, _, _, cx| this.set_all(true, cx))),
            )
            .child(
                ui::icon_button("details-collapse", IconName::CollapseAll, ui)
                    .tooltip(ui::tooltip(tr("Collapse All"), None))
                    .on_click(cx.listener(|this, _, _, cx| this.set_all(false, cx))),
            )
    }

    fn toggle_tree(&mut self, cx: &mut Context<Self>) {
        self.tree = !self.tree;
        self.rebuild();
        self.selected = self
            .rows
            .iter()
            .position(|row| matches!(row, Row::File { .. }));
        cx.notify();
    }

    fn render_rows(
        &self,
        focused: bool,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Vec<gpui::AnyElement> {
        let ui = Theme::ui(cx);
        let files = self.files();
        let highlighted = self.shown.as_ref().and_then(|(_, _, path)| path.clone());
        self.rows
            .iter()
            .enumerate()
            .map(|(at, row)| {
                let selected = self.selected == Some(at);
                let base = div()
                    .id(("details-row", at))
                    .h(px(ROW_HEIGHT))
                    .pl(px(8. + row_depth(row) as f32 * INDENT))
                    .pr_2()
                    .flex()
                    .items_center()
                    .gap_1p5()
                    .rounded(px(RADIUS_SM))
                    .whitespace_nowrap()
                    .cursor_pointer()
                    .when(!selected, |row| row.hover(move |style| style.bg(ui.hover)))
                    .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                        this.select_row(at, event, window, cx)
                    }));
                let (element, key) = match row {
                    Row::Dir {
                        path,
                        label,
                        expanded,
                        ..
                    } => (
                        base.child(
                            icons::chevron(
                                self.disclosure.chevron(path, *expanded, window),
                                ui.dim,
                            )
                            .size(px(12.)),
                        )
                        .child(folder_icon(*expanded, &ui).render().size(px(14.)))
                        .child(div().text_color(ui.text_muted).child(label.clone())),
                        path.as_str(),
                    ),
                    Row::File { index, .. } => {
                        let file = &files[*index];
                        (
                            file_row(base, &file.change, self.tree, highlighted.as_deref(), ui),
                            file.change.path.as_str(),
                        )
                    }
                };
                let element = motion::unfold_style(element, self.disclosure.unfold(at, window));
                if selected {
                    let id = SharedString::from(format!("details-selected-{key}"));
                    selected_bg(element, id, focused, ui)
                } else {
                    element.into_any_element()
                }
            })
            .collect()
    }

    fn render_info(&self, commits: &[CommitDetails], cx: &mut Context<Self>) -> gpui::AnyElement {
        let ui = Theme::ui(cx);
        let Some((repo, _, _)) = &self.shown else {
            return div().into_any_element();
        };
        let repo = *repo;
        if let [details] = commits {
            let commit = &details.commit;
            let oid = commit.oid.clone();
            let author = format!("{} <{}>", commit.author, commit.author_email);
            let committer = (commit.committer != commit.author
                || details.committer_email != commit.author_email)
                .then(|| {
                    trf(
                        "committed by {0} on {1}",
                        &[&commit.committer, &format_time(commit.commit_time)],
                    )
                });
            let branches: SharedString = match &self.branches {
                None => tr("In branches: reading…").into(),
                Some(Err(error)) => error.clone().into(),
                Some(Ok(branches)) if branches.is_empty() => tr("In no branch").into(),
                Some(Ok(branches)) => format!(
                    "{}: {}",
                    trn(branches.len(), "In {n} branch", "In {n} branches"),
                    branches.join(", ")
                )
                .into(),
            };
            div()
                .flex()
                .flex_col()
                .gap_2()
                .child(
                    div()
                        .font_family(theme::code_font())
                        .text_size(px(theme::TEXT_SM))
                        .text_color(ui.foreground)
                        // Plugins' links (part 10.3): `TRACK-142` goes to its task.
                        .child(crate::base::links::linked_plain(
                            "details-message",
                            details.message.clone().into(),
                            gpui::font(theme::code_font()),
                            ui.foreground,
                            cx,
                        )),
                )
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap_1()
                        .text_size(px(theme::TEXT_SM))
                        .child(
                            div()
                                .id("details-hash")
                                .px_1()
                                .rounded(px(RADIUS_SM))
                                .font_family(theme::code_font())
                                .text_color(ui.accent_text)
                                .cursor_pointer()
                                .hover(move |style| style.bg(ui.hover))
                                .tooltip(ui::tooltip(tr("Copy Revision Number"), None))
                                .on_click(move |_, _, cx| {
                                    cx.write_to_clipboard(ClipboardItem::new_string(oid.clone()))
                                })
                                .child(commit.short().to_string()),
                        )
                        .child(div().text_color(ui.text_muted).child(author))
                        .child(
                            div()
                                .text_color(ui.dim)
                                .child(trf("on {0}", &[&format_time(commit.author_time)])),
                        ),
                )
                .children(committer.map(|text| {
                    div()
                        .text_size(px(theme::TEXT_SM))
                        .text_color(ui.dim)
                        .child(text)
                }))
                .when(!commit.parents.is_empty(), |info| {
                    info.child(
                        div()
                            .flex()
                            .items_center()
                            .gap_1()
                            .text_size(px(theme::TEXT_SM))
                            .child(div().text_color(ui.dim).child(trn(
                                commit.parents.len(),
                                "Parent",
                                "Parents",
                            )))
                            .children(commit.parents.iter().enumerate().map(|(at, parent)| {
                                let action = git::ShowCommitInLog {
                                    repo,
                                    oid: parent.clone(),
                                };
                                div()
                                    .id(("details-parent", at))
                                    .px_1()
                                    .rounded(px(RADIUS_SM))
                                    .font_family(theme::code_font())
                                    .text_color(ui.accent_text)
                                    .cursor_pointer()
                                    .hover(move |style| style.bg(ui.hover))
                                    .on_click(move |_, window, cx| {
                                        window.dispatch_action(Box::new(action.clone()), cx)
                                    })
                                    .child(parent.chars().take(8).collect::<String>())
                            })),
                    )
                })
                .child(
                    div()
                        .text_size(px(theme::TEXT_SM))
                        .text_color(ui.dim)
                        .child(branches),
                )
                .into_any_element()
        } else {
            div()
                .flex()
                .flex_col()
                .gap_1()
                .child(ui::section_label(
                    trn(commits.len(), "{n} commit", "{n} commits"),
                    ui,
                ))
                .children(commits.iter().map(|details| {
                    let commit = &details.commit;
                    div()
                        .flex()
                        .gap_2()
                        .text_size(px(theme::TEXT_SM))
                        .child(
                            div()
                                .flex_none()
                                .font_family(theme::code_font())
                                .text_color(ui.accent_text)
                                .child(commit.short().to_string()),
                        )
                        .child(
                            div()
                                .text_color(ui.foreground)
                                .child(commit.summary.clone()),
                        )
                        .child(div().text_color(ui.dim).child(commit.author.clone()))
                }))
                .into_any_element()
        }
    }
}

/// A file's row content: its icon, the name in its status color (struck through when deleted) and,
/// dimmed, "← old path" after a rename (in a flat list, its directory).
fn file_row(
    row: gpui::Stateful<gpui::Div>,
    file: &FileChange,
    tree: bool,
    highlighted: Option<&str>,
    ui: UiColors,
) -> gpui::Stateful<gpui::Div> {
    let (dir, name) = match file.path.rsplit_once('/') {
        Some((dir, name)) => (Some(dir.to_string()), name.to_string()),
        None => (None, file.path.clone()),
    };
    let detail = match (&file.orig_path, tree) {
        (Some(orig), _) => Some(trf("← {0}", &[orig])),
        (None, false) => dir,
        (None, true) => None,
    };
    let mine = highlighted == Some(file.path.as_str());
    row.child(file_icon(&name, &ui).render().size(px(14.)))
        .child(
            div()
                .min_w_0()
                .truncate()
                .text_color(git::status_color(file.status, &ui))
                .when(mine, |name| name.font_weight(FontWeight::SEMIBOLD))
                .when(file.status == FileStatus::Deleted, |name| {
                    name.line_through()
                })
                .child(name),
        )
        .children(detail.map(|detail| {
            div()
                .min_w_0()
                .truncate()
                .text_size(px(theme::TEXT_SM))
                .text_color(ui.dim)
                .child(detail)
        }))
}

impl Render for CommitDetailsView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ui = Theme::ui(cx);
        let focused = self.focus_handle.contains_focused(window, cx);
        let root = div()
            .key_context("CommitDetails")
            .track_focus(&self.focus_handle)
            .on_action(cx.listener(|this, _: &SelectNext, _, cx| this.move_selection(1, cx)))
            .on_action(cx.listener(|this, _: &SelectPrevious, _, cx| this.move_selection(-1, cx)))
            .on_action(cx.listener(|this, _: &Expand, _, cx| this.set_expanded(true, cx)))
            .on_action(cx.listener(|this, _: &Collapse, _, cx| this.set_expanded(false, cx)))
            .on_action(cx.listener(|this, _: &ShowDiff, window, cx| this.open_diff(window, cx)))
            .on_action(
                cx.listener(|this, _: &JumpToSource, window, cx| this.jump_to_source(window, cx)),
            )
            .on_action(cx.listener(|this, _: &ToggleTree, _, cx| this.toggle_tree(cx)))
            .on_action(cx.listener(|this, _: &ExpandAll, _, cx| this.set_all(true, cx)))
            .on_action(cx.listener(|this, _: &CollapseAll, _, cx| this.set_all(false, cx)))
            .size_full()
            .flex()
            .flex_col()
            .text_size(px(theme::TEXT_MD));
        let note = |text: SharedString, color| {
            div()
                .size_full()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap_2()
                .child(icon(IconName::Commit, ui.dim).size(px(20.)))
                .child(div().text_color(color).child(text))
        };
        let empty = self
            .requested
            .as_ref()
            .is_none_or(|(_, oids, _)| oids.is_empty());
        if empty {
            return root.child(note(tr("Select a commit").into(), ui.text_muted));
        }
        // What came fades in, once per commits shown.
        let fade_in = self.arrived.is_some_and(|(_, fade)| fade);
        let shown = content_key(self.shown.as_ref());
        let appear = move |name: &'static str, element: gpui::Stateful<gpui::Div>| {
            if fade_in {
                Appear::fade().apply((name, shown), element)
            } else {
                element.into_any_element()
            }
        };
        let commits = match &self.loaded {
            // Nothing to show yet: "Reading…" comes only if the reading takes a while.
            Loaded::Reading => {
                return root.child(Appear::fade().delay(READING_DELAY).apply(
                    "details-reading",
                    note(tr("Reading…").into(), ui.text_muted),
                ));
            }
            Loaded::Failed(error) => {
                let failed = note(error.clone().into(), ui.error).id("details-failed");
                return root.child(appear("details-failed-in", failed));
            }
            Loaded::Ready { commits, .. } => commits.clone(),
        };
        let count = self.files().len();
        let rows = self.render_rows(focused, window, cx);
        let info = self.render_info(&commits, cx);
        root.child(self.render_toolbar(count, cx))
            .child(appear(
                "details-files-in",
                div()
                    .id("details-files")
                    .flex_1()
                    .min_h(px(80.))
                    .px_1()
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll)
                    .when(count == 0, |list| {
                        list.child(div().p_2().text_color(ui.dim).child(tr("No changed files")))
                    })
                    .children(rows),
            ))
            .child(div().mx_2().child(ui::divider(ui)))
            .child(appear(
                "details-info-in",
                div()
                    .id("details-info")
                    .flex_none()
                    .max_h(px(260.))
                    .p_3()
                    .overflow_y_scroll()
                    .child(info),
            ))
    }
}

/// What names the commits shown, for their fade in: one per repository, commits and file.
fn content_key(shown: Option<&(usize, Vec<String>, Option<String>)>) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    shown.hash(&mut hasher);
    hasher.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_selection_fades_in_under_its_own_name() {
        let one = (0, vec!["c1".to_string()], None);
        let two = (0, vec!["c1".to_string(), "c2".to_string()], None);
        assert_eq!(content_key(Some(&one)), content_key(Some(&one.clone())));
        assert_ne!(content_key(Some(&one)), content_key(Some(&two)));
        assert_ne!(content_key(Some(&one)), content_key(None));
    }
}
