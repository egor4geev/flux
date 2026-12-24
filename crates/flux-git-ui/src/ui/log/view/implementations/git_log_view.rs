use std::cell::Cell;
use std::collections::{BTreeSet, HashMap};
use std::rc::Rc;

use flux_git::LogFilter;
use gpui::prelude::*;
use gpui::{
    App, Context, DismissEvent, Div, Entity, EventEmitter, FocusHandle, Focusable, Point, Render,
    SharedString, UniformListScrollHandle, Window, canvas, div, px,
};

use crate::GitStore;
use crate::actions::{EditFilter, SetBranchFilter, SetDateFilter, SetRepo, SetUserFilter};
use crate::commit_details::CommitDetailsView;
use crate::graph::GraphLayout;
use crate::model::log::view::{LogColumns, LogScope, Reach, TAGS};
use crate::push_dialog::now_seconds;
use crate::ui::diff_pane::DiffPane;
use crate::ui::log::view::{
    CopyHash, ExtendNext, ExtendPrevious, FocusSearch, GitLogView, OpenDiff, PageDown, PageUp,
    Refresh, ResetFilters, SelectAll, SelectFirst, SelectLast, SelectNext, SelectParent,
    SelectPrevious, ToggleBranches,
};
use flux_base::context_menu::ContextMenu;
use flux_base::i18n::{tr, trf};
use flux_base::icons::IconName;
use flux_base::input::{InputEvent, TextInput};
use flux_base::motion::{self, Disclosure};
use flux_base::settings;
use flux_base::theme::{self, Theme};
use flux_editor::diff_view::{NextDifference, PreviousDifference};

/// Before the view is drawn for the first time.
const WIDTH: f32 = 1000.;

impl EventEmitter<DismissEvent> for GitLogView {}

impl GitLogView {
    pub fn new(
        git: Entity<GitStore>,
        repo: usize,
        scope: LogScope,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let details = cx.new(|cx| CommitDetailsView::new(git.clone(), window, cx));
        let search = cx.new(|cx| {
            TextInput::new(tr("Text or hash"), cx)
                .icon(IconName::Search)
                .compact()
        });
        let subscriptions = vec![
            cx.observe(&git, |this, _, cx| this.git_changed(cx)),
            cx.subscribe(&search, |this, _, event: &InputEvent, cx| match event {
                InputEvent::Changed => this.search_changed(cx),
            }),
        ];
        let mut view = Self {
            git: git.clone(),
            repo,
            scope,
            filter: LogFilter::default(),
            commits: Vec::new(),
            revisions: Vec::new(),
            graph: GraphLayout::new(),
            reach: Reach::default(),
            generation: 0,
            loading: false,
            stale: None,
            quiet_task: None,
            arrivals: HashMap::new(),
            exhausted: false,
            error: None,
            load_task: None,
            selected: BTreeSet::new(),
            cursor: None,
            anchor: None,
            reselect: Vec::new(),
            pending: None,
            scroll: UniformListScrollHandle::new(),
            details,
            diff: cx.new(|cx| DiffPane::new(git.clone(), cx)),
            focus_handle: cx.focus_handle(),
            width: Rc::new(Cell::new(WIDTH)),
            collapsed: BTreeSet::from([TAGS.to_string()]),
            disclosure: Disclosure::default(),
            search,
            search_task: None,
            editing: None,
            filter_at: Point::default(),
            menu: None,
            labels: HashMap::new(),
            refs_seen: None,
            head: None,
            me: None,
            refresh_task: None,
            _subscriptions: subscriptions,
        };
        // The diff of a history needs the window: it follows the rows after they change.
        if view.scope != LogScope::All {
            let me = cx.entity();
            let follow = cx.observe_in(&me, window, |this, _, window, cx| {
                this.follow_history(window, cx)
            });
            view._subscriptions.push(follow);
        }
        view.read_labels(cx);
        view.read_me(cx);
        view.reload(cx);
        view
    }

    pub fn scope(&self) -> &LogScope {
        &self.scope
    }

    pub fn repo(&self) -> usize {
        self.repo
    }

    /// The tab's caption: "Log", "History: main.rs", "History: main.rs:10–20".
    pub fn title(&self) -> SharedString {
        let name = |path: &str| path.rsplit('/').next().unwrap_or(path).to_string();
        match &self.scope {
            LogScope::All => tr("Log").into(),
            LogScope::File { path } => trf("History: {0}", &[&name(path)]).into(),
            LogScope::Lines { path, start, end } => {
                trf("History: {0}", &[&format!("{}:{start}–{end}", name(path))]).into()
            }
        }
    }

    /// The tab's tooltip: the repository-relative path of a history.
    pub fn tooltip(&self) -> Option<SharedString> {
        self.scope.path().map(|path| path.to_string().into())
    }

    /// Whether focus is anywhere in the view: the list, the search field, a filter being typed, a
    /// menu, the commit pane.
    pub fn contains_focus(&self, window: &Window, cx: &App) -> bool {
        self.focus_handle.contains_focused(window, cx)
            || self.search.focus_handle(cx).is_focused(window)
            || self
                .editing
                .as_ref()
                .is_some_and(|editing| editing.input.focus_handle(cx).is_focused(window))
            || self
                .menu
                .as_ref()
                .is_some_and(|menu| menu.menu.focus_handle(cx).is_focused(window))
            || self.details.focus_handle(cx).contains_focused(window, cx)
            || self.diff.read(cx).contains_focus(window, cx)
    }

    /// Show Commit in Log: the commit is selected and scrolled to; until its page is read, the log
    /// goes on reading (the filters are dropped if they hide it).
    pub fn show_commit(&mut self, oid: &str, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus_handle);
        if let Some(index) = self.commits.iter().position(|commit| commit.oid == oid) {
            self.select_only(index, cx);
            return;
        }
        self.pending = Some(oid.to_string());
        if self.filter != LogFilter::default() {
            self.filter = LogFilter::default();
            self.search.update(cx, |search, cx| search.set_text("", cx));
            self.search_task = None;
            self.reload(cx);
        } else if !self.loading && !self.exhausted {
            self.load_page(cx);
        } else if self.exhausted {
            self.pending = None;
        }
    }

    /// Under the editor the details show the files first, in the big window the message.
    pub(crate) fn set_big(&mut self, big: bool, cx: &mut Context<Self>) {
        self.details
            .update(cx, |details, cx| details.set_files_first(!big, cx));
    }
}

impl Focusable for GitLogView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for GitLogView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let focused = self.focus_handle.is_focused(window)
            || self
                .menu
                .as_ref()
                .is_some_and(|menu| menu.menu.focus_handle(cx).contains_focused(window, cx));
        self.arrivals
            .retain(|_, since| motion::running(*since, motion::SMOOTH));
        let columns = LogColumns::of(self.width.get(), settings::log_branches(cx));
        let body = match self.scope {
            LogScope::All => self.render_log(columns, focused, cx),
            _ => self.render_history(columns, focused, cx),
        };
        let width = self.width.clone();
        let measure = canvas(
            move |bounds, window, _| {
                if width.replace(bounds.size.width.into()) != f32::from(bounds.size.width) {
                    window.request_animation_frame();
                }
            },
            |_, _, _, _| {},
        );
        self.keys(div(), window, cx)
            .key_context("GitLog")
            .track_focus(&self.focus_handle)
            .relative()
            .size_full()
            .overflow_hidden()
            .font_family(theme::ui_font())
            .text_size(px(theme::TEXT_SM))
            .child(measure.absolute().inset_0())
            .child(body)
            .child(ContextMenu::slot(
                "log-menu",
                self.menu.as_ref().map(|menu| (&menu.menu, menu.position)),
            ))
    }
}

impl GitLogView {
    /// Branches, commits, details.
    fn render_log(&mut self, columns: LogColumns, focused: bool, cx: &mut Context<Self>) -> Div {
        let ui = Theme::ui(cx);
        let branches =
            (columns.tree > 0.).then(|| self.render_branches(columns.tree, cx).into_any_element());
        let commits = div()
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .bg(ui.editor)
            .child(self.render_filter_bar(columns, cx))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .child(self.render_list(columns, focused, cx)),
            );
        div()
            .size_full()
            .flex()
            .children(branches)
            .child(commits)
            .when(columns.details > 0., |row| {
                row.child(
                    div()
                        .flex_none()
                        .w(px(columns.details))
                        .h_full()
                        .overflow_hidden()
                        .border_l_1()
                        .border_color(ui.divider)
                        .child(self.details.clone()),
                )
            })
    }

    fn keys(&self, root: Div, window: &Window, cx: &mut Context<Self>) -> Div {
        let page = f32::from(window.viewport_size().height) / 3. / self.row_height(cx);
        let page = page.max(5.) as isize;
        root.on_action(cx.listener(|this, _: &SelectNext, _, cx| this.move_cursor(1, false, cx)))
            .on_action(
                cx.listener(|this, _: &SelectPrevious, _, cx| this.move_cursor(-1, false, cx)),
            )
            .on_action(cx.listener(|this, _: &ExtendNext, _, cx| this.move_cursor(1, true, cx)))
            .on_action(
                cx.listener(|this, _: &ExtendPrevious, _, cx| this.move_cursor(-1, true, cx)),
            )
            .on_action(
                cx.listener(move |this, _: &PageDown, _, cx| this.move_cursor(page, false, cx)),
            )
            .on_action(
                cx.listener(move |this, _: &PageUp, _, cx| this.move_cursor(-page, false, cx)),
            )
            .on_action(cx.listener(|this, _: &SelectFirst, _, cx| {
                this.move_cursor(isize::MIN / 2, false, cx)
            }))
            .on_action(cx.listener(|this, _: &SelectLast, _, cx| {
                this.move_cursor(isize::MAX / 2, false, cx)
            }))
            .on_action(cx.listener(|this, _: &SelectAll, _, cx| {
                this.selected = (0..this.commits.len()).collect();
                this.selection_changed(cx);
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &CopyHash, _, cx| this.copy_hashes(cx)))
            .on_action(cx.listener(|this, _: &OpenDiff, window, cx| this.open_diff(window, cx)))
            .on_action(cx.listener(|this, _: &FocusSearch, window, cx| {
                if this.scope == LogScope::All {
                    window.focus(&this.search.focus_handle(cx));
                }
            }))
            .on_action(cx.listener(|_, _: &ToggleBranches, _, cx| Self::toggle_branches(cx)))
            .on_action(cx.listener(|this, _: &ResetFilters, _, cx| this.reset_filters(cx)))
            .on_action(cx.listener(|this, _: &Refresh, _, cx| this.refresh(cx)))
            .on_action(cx.listener(|this, action: &SetBranchFilter, _, cx| {
                this.filter_by_branch(action.branch.clone(), cx)
            }))
            .on_action(cx.listener(|this, action: &SetUserFilter, _, cx| {
                let user = action.user.clone();
                this.set_filter(|filter| filter.authors = user.into_iter().collect(), cx)
            }))
            .on_action(cx.listener(|this, action: &SetDateFilter, _, cx| {
                let since = action.days.map(|days| now_seconds() - days as i64 * 86_400);
                this.set_filter(|filter| filter.since = since, cx)
            }))
            .on_action(cx.listener(|this, action: &EditFilter, window, cx| {
                this.edit_filter(action.kind, window, cx)
            }))
            .on_action(cx.listener(|this, action: &SetRepo, _, cx| this.set_repo(action.repo, cx)))
            .on_action(
                cx.listener(|this, _: &SelectParent, window, cx| this.select_parent(window, cx)),
            )
            .on_action(cx.listener(|this, action: &NextDifference, window, cx| {
                this.diff
                    .update(cx, |diff, cx| diff.send(action, window, cx))
            }))
            .on_action(
                cx.listener(|this, action: &PreviousDifference, window, cx| {
                    this.diff
                        .update(cx, |diff, cx| diff.send(action, window, cx))
                }),
            )
    }
}
