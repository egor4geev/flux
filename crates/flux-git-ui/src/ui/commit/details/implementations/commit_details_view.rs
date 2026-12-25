use super::commit_details::commits_details;
use std::time::{Duration, Instant};

use flux_git::GitError;
use gpui::prelude::*;
use gpui::{
    AnyElement, App, Context, Entity, FocusHandle, Focusable, Render, Stateful, Window, div, px,
    relative,
};

use crate::GitStore;
use crate::model::commit::details::{Details, Loaded, content_key, listed_files};
use crate::ui::changed_files::{ChangedFiles, ChangedFilesEvent};
use crate::ui::commit::details::CommitDetailsView;
use crate::ui::rows;
use flux_base::components::{self as ui, Copied};
use flux_base::i18n::{tr, trf};
use flux_base::icons::IconName;
use flux_base::motion::Appear;
use flux_base::theme::{Theme, UiColors};

/// Commits shown for less than this before the next one comes are being stepped through (the keys
/// repeating): the next one replaces them at once, without the fade.
const STEPPING: Duration = Duration::from_millis(400);

/// The skeleton fades in only after this: a quick reading shows nothing in between.
const READING_DELAY: Duration = Duration::from_millis(250);

const HEAD: f32 = 32.;

impl CommitDetailsView {
    pub fn new(git: Entity<GitStore>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let files = cx.new(|cx| ChangedFiles::new(git.clone(), false, cx));
        let subscriptions = vec![
            cx.observe(&files, |_, _, cx| cx.notify()),
            cx.subscribe_in(&files, window, |_, files, event, window, cx| {
                if let ChangedFilesEvent::Open(file) = event {
                    let (files, file) = (files.clone(), file.clone());
                    window.defer(cx, move |window, cx| {
                        files.update(cx, |files, cx| files.open_tab(&file, window, cx))
                    });
                }
            }),
        ];
        Self {
            git,
            focus_handle: cx.focus_handle(),
            files_first: true,
            shown: None,
            requested: None,
            loaded: Loaded::Reading,
            arrived: None,
            branches: None,
            branches_open: false,
            copied: Copied::default(),
            generation: 0,
            files,
            _subscriptions: subscriptions,
        }
    }

    /// Under the editor (`true`) the files stand over the message, in a big window under it.
    pub(crate) fn set_files_first(&mut self, files_first: bool, cx: &mut Context<Self>) {
        self.files_first = files_first;
        cx.notify();
    }

    pub(crate) fn focus_files(&self, window: &mut Window, cx: &App) {
        window.focus(&self.files.focus_handle(cx));
    }

    /// Shows the commits selected in a list (newest first): one — in full; several — their files
    /// together; none — a hint. What was shown stays until the new commits' details are read.
    pub fn show(&mut self, repo: usize, oids: Vec<String>, cx: &mut Context<Self>) {
        let requested = Some((repo, oids.clone()));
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
            self.files
                .update(cx, |files, cx| files.set_files(repo, Vec::new(), cx));
            cx.notify();
            return;
        }
        let generation = self.generation;
        let read = self
            .git
            .update(cx, |git, cx| commits_details(git, repo, oids, cx));
        cx.spawn(async move |this, cx| {
            let result = read.await;
            this.update(cx, |this, cx| {
                if this.generation == generation {
                    this.details_read(repo, result, cx);
                }
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    /// The details of the selection asked for last were read: they replace what was shown.
    fn details_read(
        &mut self,
        repo: usize,
        result: Result<Details, GitError>,
        cx: &mut Context<Self>,
    ) {
        let stepping = self.arrived.is_some_and(|(at, _)| at.elapsed() < STEPPING);
        self.arrived = Some((Instant::now(), !stepping));
        self.shown = self.requested.clone();
        self.branches = None;
        let files;
        (self.loaded, files) = match result {
            Ok((commits, files)) => (Loaded::Ready { commits }, listed_files(files)),
            Err(error) => (Loaded::Failed(error.to_string()), Vec::new()),
        };
        self.files
            .update(cx, |list, cx| list.set_files(repo, files, cx));
        self.read_branches(cx);
        self.read_counts(cx);
        cx.notify();
    }

    /// The single commit shown.
    fn single(&self) -> Option<(usize, String)> {
        let (Some((repo, oids)), Loaded::Ready { .. }) = (&self.shown, &self.loaded) else {
            return None;
        };
        match oids.as_slice() {
            [oid] => Some((*repo, oid.clone())),
            _ => None,
        }
    }

    /// "In N branches" of a single commit: read after the rest (it may take a while).
    fn read_branches(&mut self, cx: &mut Context<Self>) {
        let Some((repo, oid)) = self.single() else {
            return;
        };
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

    /// The lines of a single commit's files: one call of git, after the files are on screen.
    fn read_counts(&mut self, cx: &mut Context<Self>) {
        let Some((repo, oid)) = self.single() else {
            return;
        };
        let generation = self.generation;
        let read = self.git.update(cx, |git, cx| {
            git.read(repo, cx, move |repo| {
                flux_git::commit_line_counts(repo, &oid)
            })
        });
        cx.spawn(async move |this, cx| {
            if let Ok(counts) = read.await {
                this.update(cx, |this, cx| {
                    if this.generation == generation {
                        this.files
                            .update(cx, |files, cx| files.set_counts(counts, cx));
                    }
                })
                .ok();
            }
        })
        .detach();
    }

    /// "Changed files · 2" with the grouping.
    fn render_files_head(&self, ui: UiColors, cx: &App) -> impl IntoElement + use<> {
        let count = self.files.read(cx).len();
        div()
            .flex_none()
            .h(px(HEAD))
            .pl(px(14.))
            .pr(px(8.))
            .flex()
            .items_center()
            .gap_0p5()
            .text_size(px(12.))
            .text_color(ui.text_soft)
            .font_weight(gpui::FontWeight::SEMIBOLD)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .child(trf("Changed files · {0}", &[&count])),
            )
            .children(ChangedFiles::tools(&self.files, ui, cx))
    }

    fn render_files(&self, ui: UiColors, cx: &App) -> AnyElement {
        let files = self.files.read(cx);
        if files.len() == 0 {
            return div()
                .px(px(14.))
                .pb_2()
                .text_size(px(12.))
                .text_color(ui.text_muted)
                .child(tr("No changed files"))
                .into_any_element();
        }
        let height = files.row_count() as f32 * rows::row_height(cx) + 8.;
        // Stretched by its column: `w_full` next to a message that wraps comes out as no width at all.
        let list = div().child(self.files.clone());
        match self.files_first {
            // As tall as the files are, but the message keeps the larger half.
            true => list
                .flex_initial()
                .h(px(height))
                .max_h(relative(0.46))
                .into_any_element(),
            false => list.flex_1().min_h_0().into_any_element(),
        }
    }

    fn skeleton(ui: UiColors) -> impl IntoElement {
        div()
            .size_full()
            .p(px(14.))
            .flex()
            .flex_col()
            .gap(px(13.))
            .overflow_hidden()
            .children([170., 120., 190., 130., 150., 110.].map(|width| ui::skeleton(width, ui)))
    }
}

impl Focusable for CommitDetailsView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for CommitDetailsView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ui = Theme::ui(cx);
        let root = div()
            .track_focus(&self.focus_handle)
            .size_full()
            .flex()
            .flex_col()
            .text_size(px(12.5));
        let empty = self
            .requested
            .as_ref()
            .is_none_or(|(_, oids)| oids.is_empty());
        if empty {
            let title = tr("Select a commit");
            let detail = tr("Its message and files show up here.");
            let hint = ui::empty_state(IconName::Commit, title, detail, ui);
            return root.child(hint.size_full());
        }
        // What came fades in, once per commits shown.
        let fade_in = self.arrived.is_some_and(|(_, fade)| fade);
        let shown = content_key(self.shown.as_ref());
        let appear = move |name: &'static str, element: Stateful<gpui::Div>| {
            if fade_in {
                Appear::fade().apply((name, shown), element)
            } else {
                element.into_any_element()
            }
        };
        let commits = match &self.loaded {
            // Nothing to show yet: the skeleton comes only if the reading takes a while.
            Loaded::Reading => {
                return root.child(Appear::fade().delay(READING_DELAY).apply(
                    "details-reading",
                    div().size_full().child(Self::skeleton(ui)),
                ));
            }
            Loaded::Failed(error) => {
                let title = tr("Couldn’t read the commit");
                let failed = ui::empty_state(IconName::Warning, title, error.clone(), ui);
                let failed = failed.size_full().id("details-failed");
                return root.child(appear("details-failed-in", failed));
            }
            Loaded::Ready { commits } => commits.clone(),
        };
        let info = div()
            .id("details-info")
            .w_full()
            .px(px(14.))
            .pt(px(13.))
            .pb_2()
            .overflow_y_scroll()
            .child(self.render_info(&commits, cx));
        let info = match self.files_first {
            true => info
                .flex_1()
                .min_h_0()
                .border_t_1()
                .border_color(ui.divider),
            false => info.flex_initial().min_h_0().max_h(relative(0.58)),
        };
        let info = appear("details-info-in", info);
        let head = self.render_files_head(ui, cx);
        let files = self.render_files(ui, cx);
        match self.files_first {
            true => root.child(head).child(files).child(info),
            false => root.child(info).child(
                div()
                    .flex_1()
                    .min_h(px(HEAD + 70.))
                    .flex()
                    .flex_col()
                    .border_t_1()
                    .border_color(ui.divider)
                    .child(head)
                    .child(files),
            ),
        }
    }
}
