use std::sync::Arc;

use flux_git::PullMode;
use gpui::prelude::*;
use gpui::{
    AnyElement, App, ClickEvent, Context, DismissEvent, Entity, EventEmitter, FocusHandle,
    Focusable, Render, ScrollHandle, Window, div, px,
};

use crate::GitStore;
use crate::model::sync::{default_remote, split_remote_branch};
use crate::ui::sync::{Confirm, Dismiss, PullDialog, SelectNext, SelectPrevious, run_pull};
use flux_base::components::{self as ui, RADIUS_SM};
use flux_base::i18n::{tr, trf};
use flux_base::icons::{IconName, icon};
use flux_base::input::{InputEvent, TextInput};
use flux_base::sheet::{self, Sheet, SheetButton};
use flux_base::theme::{self, Theme};

/// Rows of the Pull dialog's list of remote branches.
const BRANCH_ROW_HEIGHT: f32 = 26.;

const BRANCH_ROWS: usize = 5;

const MIN_BRANCH_ROWS: usize = 3;

impl EventEmitter<DismissEvent> for PullDialog {}

impl PullDialog {
    pub fn new(
        git: Entity<GitStore>,
        repo: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let branch = cx.new(|cx| TextInput::new(tr("branch"), cx).code().in_dialog());
        let mut subscriptions =
            vec![
                cx.subscribe_in(&branch, window, |this, _, event, _, cx| match event {
                    InputEvent::Changed => this.filter(cx),
                }),
            ];
        // Branches arrive after a fetch: the list follows the hub.
        subscriptions.push(cx.observe(&git, |this, _, cx| this.refs_changed(cx)));
        git.update(cx, |git, cx| git.reload_refs(repo, cx));
        let mut dialog = Self {
            git,
            repo,
            refs: Arc::default(),
            remote: None,
            branch,
            matches: Vec::new(),
            highlighted: None,
            suggested: String::new(),
            mode: PullMode::Merge,
            list_scroll: ScrollHandle::new(),
            _subscriptions: subscriptions,
        };
        dialog.select_repo(repo, cx);
        dialog
    }

    /// The repository changed (or the dialog opened): its remotes, the upstream's remote and branch.
    fn select_repo(&mut self, repo: usize, cx: &mut Context<Self>) {
        self.repo = repo;
        self.refs = self.git.read(cx).refs(repo);
        let upstream = self.upstream(cx);
        self.remote = default_remote(
            &self.refs.remotes,
            upstream.as_ref().map(|(r, _)| r.as_str()),
        );
        let branch = upstream
            .map(|(_, branch)| branch)
            .or_else(|| self.git.read(cx).current_branch(repo))
            .unwrap_or_default();
        self.suggested = branch.clone();
        self.branch.update(cx, |input, cx| {
            input.set_text(&branch, cx);
            input.select_all(cx);
        });
        self.filter(cx);
    }

    /// New refs from the hub (the first read, a fetch): the remote is chosen if it wasn't yet.
    fn refs_changed(&mut self, cx: &mut Context<Self>) {
        let refs = self.git.read(cx).refs(self.repo);
        if Arc::ptr_eq(&refs, &self.refs) {
            return;
        }
        let first = self.refs.remotes.is_empty() && !refs.remotes.is_empty();
        self.refs = refs;
        if first {
            let repo = self.repo;
            return self.select_repo(repo, cx);
        }
        self.filter(cx);
    }

    /// The current branch's upstream, as (remote, branch).
    fn upstream(&self, cx: &App) -> Option<(String, String)> {
        let entry = self.git.read(cx).repos().get(self.repo)?;
        let upstream = entry.status.branch.upstream.as_deref()?;
        split_remote_branch(upstream, &self.refs.remotes)
    }

    fn remote_name(&self) -> Option<&str> {
        self.remote
            .and_then(|index| self.refs.remotes.get(index))
            .map(String::as_str)
    }

    /// The remote's branches that contain the field's text (all of them while it holds the
    /// suggested branch).
    fn filter(&mut self, cx: &mut Context<Self>) {
        let query = self.branch.read(cx).text().trim().to_lowercase();
        let filtering = !query.is_empty() && query != self.suggested.to_lowercase();
        let remote = self.remote_name().map(str::to_string);
        self.matches = self
            .refs
            .remote
            .iter()
            .filter(|reference| reference.remote.as_deref() == remote.as_deref())
            .map(|reference| reference.short_name().to_string())
            .filter(|name| !filtering || name.to_lowercase().contains(&query))
            .collect();
        // The exact branch goes first, highlighted: it is what ↵ pulls.
        let exact = self
            .matches
            .iter()
            .position(|name| name.to_lowercase() == query);
        if let Some(at) = exact {
            let name = self.matches.remove(at);
            self.matches.insert(0, name);
        }
        self.highlighted = exact.map(|_| 0);
        cx.notify();
    }

    fn next_repo(&mut self, cx: &mut Context<Self>) {
        let count = self.git.read(cx).repos().len();
        if count > 1 {
            self.select_repo((self.repo + 1) % count, cx);
        }
    }

    fn next_remote(&mut self, cx: &mut Context<Self>) {
        let count = self.refs.remotes.len();
        if count > 1 {
            self.remote = Some(self.remote.map_or(0, |at| (at + 1) % count));
            self.filter(cx);
        }
    }

    fn move_highlight(&mut self, step: isize, cx: &mut Context<Self>) {
        if self.matches.is_empty() {
            return;
        }
        let last = self.matches.len() as isize - 1;
        let next = match self.highlighted {
            Some(at) => (at as isize + step).clamp(0, last),
            None if step > 0 => 0,
            None => last,
        } as usize;
        self.choose(next, cx);
    }

    /// A branch of the list goes into the field.
    fn choose(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(name) = self.matches.get(index).cloned() else {
            return;
        };
        self.highlighted = Some(index);
        self.list_scroll.scroll_to_item(index);
        // Setting the text filters the list again: keep it as it is while choosing.
        let matches = std::mem::take(&mut self.matches);
        self.branch
            .update(cx, |input, cx| input.set_text(&name, cx));
        self.matches = matches;
        self.highlighted = Some(index);
        cx.notify();
    }

    fn can_pull(&self, cx: &App) -> bool {
        self.remote_name().is_some() && !self.branch.read(cx).text().trim().is_empty()
    }

    fn confirm(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.can_pull(cx) {
            return;
        }
        let Some(remote) = self.remote_name().map(str::to_string) else {
            return;
        };
        let branch = self.branch.read(cx).text().trim().to_string();
        let (repo, mode) = (self.repo, self.mode);
        let git = self.git.clone();
        cx.emit(DismissEvent);
        run_pull(git, repo, remote, branch, mode, window, cx);
    }

    fn render_branches(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let ui = Theme::ui(cx);
        let rows: Vec<_> = self
            .matches
            .iter()
            .enumerate()
            .map(|(index, name)| {
                let selected = self.highlighted == Some(index);
                div()
                    .id(("pull-branch", index))
                    .h(px(BRANCH_ROW_HEIGHT))
                    .px_2()
                    .flex()
                    .items_center()
                    .gap_1p5()
                    .rounded(px(RADIUS_SM))
                    .cursor_pointer()
                    .when(selected, |row| row.bg(ui.list_selected))
                    .when(!selected, |row| row.hover(move |style| style.bg(ui.hover)))
                    .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                        this.choose(index, cx);
                        if event.click_count() == 2 {
                            this.confirm(window, cx);
                        }
                    }))
                    .child(icon(IconName::Branch, ui.dim).size(px(12.)))
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .font_family(theme::code_font())
                            .text_size(px(theme::TEXT_SM))
                            .child(name.clone()),
                    )
            })
            .collect();
        let empty = rows.is_empty();
        let note = if self.refs.remotes.is_empty() {
            tr("No remotes: add one with git remote add")
        } else {
            tr("No such branch on the remote yet — fetch first")
        };
        div()
            .id("pull-branches")
            .h(px(BRANCH_ROW_HEIGHT
                * self.matches.len().clamp(MIN_BRANCH_ROWS, BRANCH_ROWS)
                    as f32
                + 8.))
            .p_1()
            .rounded(px(ui::RADIUS_MD))
            .border_1()
            .border_color(ui.island_border)
            .overflow_y_scroll()
            .track_scroll(&self.list_scroll)
            .when(empty, |list| {
                list.child(
                    div()
                        .px_2()
                        .py_1p5()
                        .text_size(px(theme::TEXT_SM))
                        .text_color(ui.dim)
                        .child(note),
                )
            })
            .children(rows)
    }

    /// The ways to join the branch, one under another.
    fn render_modes(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let ui = Theme::ui(cx);
        [
            (PullMode::Merge, tr("Merge")),
            (PullMode::Rebase, tr("Rebase")),
            (PullMode::FastForwardOnly, tr("Fast-forward only")),
        ]
        .into_iter()
        .enumerate()
        .map(|(index, (mode, label))| {
            sheet::option(("pull-mode", index), label, None, self.mode == mode, ui)
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.mode = mode;
                    cx.notify();
                }))
                .into_any_element()
        })
        .collect()
    }

    /// Where from: the repository when there are several, the remote, and the branch in the field. A click on a
    /// name goes to the next one.
    fn render_source(&self, cx: &mut Context<Self>) -> AnyElement {
        let ui = Theme::ui(cx);
        let git = self.git.read(cx);
        let several = git.repos().len() > 1;
        let repo_name = git.repo_name(self.repo);
        let remote = self.remote_name().unwrap_or("—").to_string();
        let several_remotes = self.refs.remotes.len() > 1;
        let chip = |id: &'static str, text: String, cycles: bool, tooltip: &'static str| {
            div()
                .id(id)
                .flex_none()
                .max_w(px(170.))
                .h(px(32.))
                .px(px(10.))
                .flex()
                .items_center()
                .gap_1p5()
                .rounded(px(RADIUS_SM))
                .border_1()
                .border_color(ui.input_border)
                .bg(ui.input_background)
                .text_size(px(12.5))
                .child(div().min_w_0().truncate().child(text))
                .when(cycles, |chip| {
                    chip.cursor_pointer()
                        .hover(move |style| style.border_color(ui.text_muted))
                        .tooltip(ui::tooltip(tooltip, None))
                        .child(
                            icon(IconName::ChevronDown, ui.text_muted)
                                .size(px(12.))
                                .flex_none(),
                        )
                })
        };
        div()
            .flex()
            .items_center()
            .gap_2()
            .when(several, |row| {
                row.child(
                    chip("pull-repo", repo_name, true, tr("Another repository"))
                        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.next_repo(cx))),
                )
            })
            .child(
                chip("pull-remote", remote, several_remotes, tr("Another remote"))
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.next_remote(cx))),
            )
            .child(div().flex_1().min_w_0().child(self.branch.clone()))
            .into_any_element()
    }
}

impl Focusable for PullDialog {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.branch.focus_handle(cx)
    }
}

impl Render for PullDialog {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ui = Theme::ui(cx);
        let current = self
            .git
            .read(cx)
            .current_branch(self.repo)
            .unwrap_or_else(|| tr("detached HEAD").to_string());
        let source = self.render_source(cx);
        Sheet::new(IconName::Pull, trf("Pull into “{0}”", &[&current]))
            .keys("PullDialog", &self.branch.focus_handle(cx))
            .child(sheet::field(tr("Branch on the server"), source, None, ui))
            .child(self.render_branches(cx))
            .children(self.render_modes(cx))
            .cancel(
                tr("Cancel"),
                cx.listener(|_, _, _, cx| cx.emit(DismissEvent)),
            )
            .button(
                SheetButton::main(
                    tr("Pull"),
                    cx.listener(|this, _: &ClickEvent, window, cx| this.confirm(window, cx)),
                )
                .enabled(self.can_pull(cx)),
            )
            .draw(window, cx)
            .on_action(cx.listener(|this, _: &Confirm, window, cx| this.confirm(window, cx)))
            .on_action(cx.listener(|_, _: &Dismiss, _, cx| cx.emit(DismissEvent)))
            .on_action(cx.listener(|this, _: &SelectNext, _, cx| this.move_highlight(1, cx)))
            .on_action(cx.listener(|this, _: &SelectPrevious, _, cx| this.move_highlight(-1, cx)))
    }
}
