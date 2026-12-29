use std::path::Path;

use gpui::prelude::*;
use gpui::{
    Action, App, Context, Entity, EventEmitter, FocusHandle, Focusable, Render, Window, div, px,
};

use crate::GitStore;
use crate::actions::OpenSource;
use crate::ui::diff_pane::{DiffPane, DiffPaneEvent, DiffTarget};
use flux_base::components as ui;
use flux_base::theme::Theme;
use flux_editor::Editor;
use flux_editor::diff_view::{DiffSide, DiffView, DiffViewEvent};

impl EventEmitter<DiffPaneEvent> for DiffPane {}

impl DiffPane {
    pub(crate) fn new(git: Entity<GitStore>, cx: &mut Context<Self>) -> Self {
        // An editor made for the pane has no tab to save it from.
        let saved = cx.on_release(|this, cx| this.leave_file(cx));
        Self {
            git,
            brief: false,
            target: None,
            view: None,
            events: None,
            focus_handle: cx.focus_handle(),
            _subscriptions: vec![saved],
        }
    }

    /// Its diffs are small ones, for a pane that has little room.
    pub(crate) fn brief(mut self) -> Self {
        self.brief = true;
        self
    }

    /// Compares something else; the same target changes nothing.
    pub(crate) fn show(
        &mut self,
        target: Option<DiffTarget>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.target == target {
            return;
        }
        self.leave_file(cx);
        self.view = None;
        self.events = None;
        self.target = target;
        if let Some(target) = self.target.clone() {
            if target.right == DiffSide::WorkingCopy && target.path.exists() {
                cx.emit(DiffPaneEvent::Working(target.path));
            } else {
                self.make_view(None, false, window, cx);
            }
        }
        cx.notify();
    }

    /// The answer to [`DiffPaneEvent::Working`]: the file's editor (`None` — it couldn't be read); `owned` — made for
    /// this pane, no tab holds it.
    pub(crate) fn show_working(
        &mut self,
        path: &Path,
        working: Option<Entity<Editor>>,
        owned: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // Another file may be chosen meanwhile.
        let awaited = self.view.is_none()
            && self
                .target
                .as_ref()
                .is_some_and(|target| target.right == DiffSide::WorkingCopy && target.path == path);
        if awaited {
            self.make_view(working, owned, window, cx);
        }
    }

    fn make_view(
        &mut self,
        working: Option<Entity<Editor>>,
        owned: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(target) = self.target.clone() else {
            return;
        };
        let git = self.git.clone();
        let brief = self.brief;
        flux_base::telemetry::record(flux_base::telemetry::Metric::FirstDiffReviewed);
        let view = cx.new(|cx| {
            let DiffTarget {
                repo,
                path,
                left,
                right,
            } = target;
            let mut view = DiffView::compare(path, repo, left, right, git, working, window, cx);
            view.set_owns_working(owned);
            if brief {
                view.show_brief();
            }
            view
        });
        self.events = Some(cx.subscribe_in(&view, window, |_, _, event, window, cx| {
            if let DiffViewEvent::OpenFile(location) = event {
                let location = location.clone();
                window.dispatch_action(Box::new(OpenSource { location }), cx);
            }
        }));
        self.view = Some(view);
        cx.notify();
    }

    fn leave_file(&mut self, cx: &mut App) {
        let Some(view) = &self.view else {
            return;
        };
        let view = view.read(cx);
        let owned = view.working().filter(|_| view.owns_working()).cloned();
        if let Some(editor) = owned.filter(|editor| editor.read(cx).document().is_modified()) {
            editor.update(cx, |editor, cx| editor.save(cx)).detach();
        }
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.target.is_none()
    }

    /// The keys go to the diff: also while the file is in sight in its own tab.
    pub(crate) fn focus(&self, window: &mut Window, cx: &mut App) {
        if let Some(view) = &self.view {
            view.update(cx, |view, cx| view.come_forward(cx));
            window.focus(&view.focus_handle(cx));
        }
    }

    /// An action of the diff sent from the list beside it (F7).
    pub(crate) fn send(&self, action: &dyn Action, window: &mut Window, cx: &mut App) {
        if let Some(view) = &self.view {
            view.update(cx, |view, cx| view.come_forward(cx));
            view.focus_handle(cx).dispatch_action(action, window, cx);
        }
    }

    pub(crate) fn contains_focus(&self, window: &Window, cx: &App) -> bool {
        self.view
            .as_ref()
            .is_some_and(|view| view.focus_handle(cx).contains_focused(window, cx))
    }
}

impl Focusable for DiffPane {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        match &self.view {
            Some(view) => view.focus_handle(cx),
            None => self.focus_handle.clone(),
        }
    }
}

impl Render for DiffPane {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ui = Theme::ui(cx);
        let pane = div().size_full().overflow_hidden().bg(ui.editor);
        match (&self.view, &self.target) {
            (Some(view), _) => pane.child(view.clone()),
            (None, Some(_)) => pane
                .p(px(16.))
                .flex()
                .flex_col()
                .gap(px(12.))
                .children([320., 240., 400., 280.].map(|width| ui::skeleton(width, ui))),
            (None, None) => pane,
        }
    }
}
