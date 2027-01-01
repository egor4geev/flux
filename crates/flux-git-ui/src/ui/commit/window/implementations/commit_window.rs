use std::path::Path;

use flux_git::FileStatus;
use gpui::prelude::*;
use gpui::{
    AnyElement, App, ClickEvent, Context, DismissEvent, Entity, EventEmitter, FocusHandle,
    Focusable, FontWeight, Render, Window, div, px,
};

use crate::GitStore;
use crate::actions::{OpenCompareDiff, OpenMerge, OpenSource};
use crate::api::CommitWindowEvent;
use crate::commit_panel::CommitPanel;
use crate::ui::commit::panel::{CommitAndPush, CommitChanges};
use crate::ui::commit::window::{Close, CommitWindow, Preview, PreviewKey};
use crate::ui::diff_pane::DiffPane;
use crate::vcs_menu::rollback_file;
use flux_base::components as ui;
use flux_base::i18n::{tr, trf};
use flux_base::icons::{IconName, icon};
use flux_base::theme::{Theme, UiColors};
use flux_editor::Editor;
use flux_editor::diff_view::{
    DiffSide, DiffView, DiffViewEvent, NextDifference, PreviousDifference,
};

const WIDTH: f32 = 1180.;
const HEIGHT: f32 = 800.;

/// What is left of the workspace around the window.
const AROUND: (f32, f32) = (56., 92.);

const HEAD: f32 = 44.;

const PANEL: f32 = 330.;

impl EventEmitter<DismissEvent> for CommitWindow {}

impl EventEmitter<CommitWindowEvent> for CommitWindow {}

impl CommitWindow {
    pub fn new(
        git: Entity<GitStore>,
        panel: Entity<CommitPanel>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let focus_handle = cx.focus_handle();
        let subscriptions = vec![
            cx.observe_in(&panel, window, |this, _, window, cx| {
                this.follow(window, cx)
            }),
            cx.on_focus(&focus_handle, window, |this, window, cx| {
                this.panel
                    .update(cx, |panel, cx| panel.focus_changes(window, cx))
            }),
            // The island draws the panel again when this window is gone (it may be fading out until then).
            cx.on_release(|this, cx| {
                this.leave_file(cx);
                this.panel
                    .update(cx, |panel, cx| panel.set_in_window(false, cx));
            }),
        ];
        panel.update(cx, |panel, cx| panel.set_in_window(true, cx));
        // The workspace hears the question for the editor after it has subscribed; the list gets the keys at once, also
        // while Flux itself isn't in front (no focus events come then).
        cx.defer_in(window, |this, window, cx| {
            this.follow(window, cx);
            this.panel
                .update(cx, |panel, cx| panel.focus_changes(window, cx));
        });
        let stash = cx.new(|cx| DiffPane::new(git.clone(), cx));
        Self {
            on_stash: false,
            stash,
            git,
            panel,
            key: None,
            preview: Preview::Nothing,
            focus_handle,
            diff_events: None,
            _subscriptions: subscriptions,
        }
    }

    /// The preview follows the file chosen in the panel.
    fn follow(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let stashed = self.panel.read(cx).stash_target(cx);
        if self.on_stash != stashed.is_some() {
            self.on_stash = stashed.is_some();
            cx.notify();
        }
        self.stash.update(cx, |stash, cx| {
            stash.show(stashed.flatten(), window, cx);
        });
        let chosen = self.panel.read(cx).chosen_change();
        let key = chosen.as_ref().map(|(change, before_agent)| PreviewKey {
            repo: change.repo,
            path: change.path.clone(),
            status: change.status,
            before_agent: *before_agent,
        });
        if key == self.key {
            return;
        }
        self.leave_file(cx);
        self.key = key;
        self.diff_events = None;
        self.preview = match chosen {
            None => Preview::Nothing,
            Some((change, _)) if change.status == FileStatus::Conflicted => {
                Preview::Conflict(name_of(&change.path).into())
            }
            Some((change, _)) => {
                let path = change.path.clone();
                self.preview = Preview::Reading(change);
                if path.exists() {
                    cx.emit(CommitWindowEvent::Working(path));
                } else {
                    self.show_working(&path, None, false, window, cx);
                }
                return cx.notify();
            }
        };
        cx.notify();
    }

    /// The answer to [`CommitWindowEvent::Working`]: the file's editor (`None` — it couldn't be read, or is deleted);
    /// `owned` — made for this window, no tab holds it.
    pub fn show_working(
        &mut self,
        path: &Path,
        working: Option<Entity<Editor>>,
        owned: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // Another file may be chosen meanwhile.
        let Preview::Reading(change) = &self.preview else {
            return;
        };
        if change.path != path {
            return;
        }
        let change = change.clone();
        let original = self.panel.read(cx).text_before_agent(&change, cx);
        let git = self.git.clone();
        flux_base::telemetry::record(flux_base::telemetry::Metric::FirstDiffReviewed);
        let view = cx.new(|cx| match original {
            Some(text) => {
                let before = DiffSide::Text {
                    label: tr("Before agent").to_string(),
                    text,
                };
                let after = DiffSide::WorkingCopy;
                let (path, repo) = (change.path, change.repo);
                let mut view =
                    DiffView::compare(path, repo, before, after, git, working, window, cx);
                view.set_owns_working(owned);
                view
            }
            None => DiffView::new(change.path, git, working, owned, window, cx),
        });
        let follow = cx.subscribe_in(&view, window, |this, view, event, window, cx| match event {
            DiffViewEvent::OpenFile(location) => {
                cx.emit(CommitWindowEvent::OpenFile(location.clone()))
            }
            DiffViewEvent::RollBack => {
                let path = view.read(cx).path().to_path_buf();
                rollback_file(this.git.clone(), &path, window, cx)
            }
            DiffViewEvent::Close => cx.emit(DismissEvent),
        });
        self.diff_events = Some(follow);
        // The file's own tab may be in sight behind this window.
        view.update(cx, |view, cx| view.come_forward(cx));
        self.preview = Preview::Diff(view);
        cx.notify();
    }

    /// The keys go to the diff (↵ and a double click on a file).
    pub fn focus_diff(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.on_stash {
            window.focus(&self.stash.focus_handle(cx));
        } else if let Preview::Diff(view) = &self.preview {
            window.focus(&view.focus_handle(cx));
        }
    }

    /// What was changed in an editor no tab holds is saved: there will be nowhere to save it from.
    fn leave_file(&mut self, cx: &mut App) {
        let Preview::Diff(view) = &self.preview else {
            return;
        };
        let view = view.read(cx);
        let owned = view.working().filter(|_| view.owns_working()).cloned();
        if let Some(editor) = owned.filter(|editor| editor.read(cx).document().is_modified()) {
            editor.update(cx, |editor, cx| editor.save(cx)).detach();
        }
    }

    fn to_diff(&self, action: &dyn gpui::Action, window: &mut Window, cx: &mut App) {
        if self.on_stash {
            let stash = self.stash.clone();
            stash.update(cx, |stash, cx| stash.send(action, window, cx));
        } else if let Preview::Diff(view) = &self.preview {
            view.focus_handle(cx).dispatch_action(action, window, cx);
        }
    }

    fn render_head(&self, ui: UiColors, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        div()
            .flex_none()
            .h(px(HEAD))
            .pl(px(16.))
            .pr(px(10.))
            .flex()
            .items_center()
            .gap(px(9.))
            .border_b_1()
            .border_color(ui.divider)
            .child(icon(IconName::Commit, ui.text_soft).size(px(15.)))
            .child(
                div()
                    .flex_1()
                    .text_size(px(14.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(tr("Changes")),
            )
            .child(
                ui::icon_button("commit-window-close", IconName::Close, ui)
                    .tooltip(ui::tooltip(tr("Close"), Some("⎋".into())))
                    .on_click(cx.listener(|_, _: &ClickEvent, _, cx| cx.emit(DismissEvent))),
            )
    }

    fn render_preview(&self, ui: UiColors, cx: &mut Context<Self>) -> AnyElement {
        if self.on_stash {
            if self.stash.read(cx).is_empty() {
                let hint = tr("Its changes show up on the right.");
                return ui::empty_state(IconName::Stash, tr("Select a stash"), hint, ui)
                    .size_full()
                    .into_any_element();
            }
            return self.stash.clone().into_any_element();
        }
        match &self.preview {
            Preview::Nothing => ui::empty_state(
                IconName::Diff,
                tr("Select a file"),
                tr("Its diff shows up on the right."),
                ui,
            )
            .size_full()
            .into_any_element(),
            Preview::Conflict(name) => {
                let merge = ui::primary_button("commit-window-merge", tr("Merge…"), true, ui)
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                        let Some(key) = &this.key else {
                            return;
                        };
                        let action = OpenMerge {
                            repo: key.repo,
                            path: key.path.clone(),
                        };
                        cx.emit(DismissEvent);
                        window.defer(cx, move |window, cx| {
                            window.dispatch_action(Box::new(action), cx)
                        });
                    }));
                let title = trf("Conflict in {0}", &[name]);
                let detail = tr("Put the common text together out of the two versions.");
                ui::empty_state(IconName::Warning, title, detail, ui)
                    .size_full()
                    .child(merge)
                    .into_any_element()
            }
            Preview::Reading(_) => div()
                .p(px(16.))
                .flex()
                .flex_col()
                .gap(px(12.))
                .children([320., 240., 400., 280.].map(|width| ui::skeleton(width, ui)))
                .into_any_element(),
            Preview::Diff(view) => view.clone().into_any_element(),
        }
    }
}

fn name_of(path: &Path) -> String {
    path.file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}

impl Focusable for CommitWindow {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for CommitWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ui = Theme::ui(cx);
        let size = window.viewport_size();
        let width = WIDTH.min(f32::from(size.width) - AROUND.0);
        let height = HEIGHT.min(f32::from(size.height) - AROUND.1);
        ui::window(ui)
            .key_context("CommitWindow")
            .track_focus(&self.focus_handle)
            .w(px(width))
            .h(px(height))
            .on_action(cx.listener(|_, _: &Close, _, cx| cx.emit(DismissEvent)))
            .on_action(cx.listener(|_, _: &flux_editor::Cancel, _, cx| cx.emit(DismissEvent)))
            .on_action(cx.listener(|this, action: &NextDifference, window, cx| {
                this.to_diff(action, window, cx)
            }))
            .on_action(
                cx.listener(|this, action: &PreviousDifference, window, cx| {
                    this.to_diff(action, window, cx)
                }),
            )
            .on_action(cx.listener(|this, _: &CommitChanges, window, cx| {
                this.panel
                    .update(cx, |panel, cx| panel.commit_checked(false, window, cx))
            }))
            .on_action(cx.listener(|this, _: &CommitAndPush, window, cx| {
                this.panel
                    .update(cx, |panel, cx| panel.commit_checked(true, window, cx))
            }))
            // A file of a stash is already compared beside the list.
            .on_action(
                cx.listener(|this, _: &OpenCompareDiff, window, cx| this.focus_diff(window, cx)),
            )
            .on_action(cx.listener(|_, action: &OpenSource, window, cx| {
                let action = action.clone();
                cx.emit(DismissEvent);
                window.defer(cx, move |window, cx| {
                    window.dispatch_action(Box::new(action), cx)
                });
            }))
            // The merge tool is a tab under this window.
            .on_action(cx.listener(|_, action: &OpenMerge, window, cx| {
                let action = action.clone();
                cx.emit(DismissEvent);
                window.defer(cx, move |window, cx| {
                    window.dispatch_action(Box::new(action), cx)
                });
            }))
            .child(self.render_head(ui, cx))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .child(
                        div()
                            .flex_shrink()
                            .w(px(PANEL))
                            .min_w(px(220.))
                            .h_full()
                            .rounded_bl(px(ui::RADIUS_XL))
                            .bg(ui.island)
                            .border_r_1()
                            .border_color(ui.divider)
                            .child(self.panel.clone()),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            // The editors' square backgrounds keep away from the round corner.
                            .pb(px(ui::RADIUS_XL))
                            .rounded_br(px(ui::RADIUS_XL))
                            .bg(ui.editor)
                            .child(self.render_preview(ui, cx)),
                    ),
            )
    }
}
