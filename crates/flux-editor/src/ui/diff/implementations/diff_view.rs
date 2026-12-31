use std::path::{Path, PathBuf};
use std::rc::Rc;

use gpui::prelude::*;
use gpui::{
    AnyElement, App, Context, Entity, EventEmitter, FocusHandle, Focusable, Render, SharedString,
    Window, div,
};

use crate::api::{DiffSide, DiffViewEvent};
use crate::model::diff::{Base, Compare, RightState, Side, is_stash_pair, short_label};
use crate::services::diff::canonical;
use crate::ui::diff::{
    AcceptProposal, DiffView, GitStore, JumpToSource, NextDifference, Pictures, PreviousDifference,
    ProposalOwner, RejectProposal, RevertChange, RollbackFile, ToggleUnified, UnifiedByChoice,
};
use crate::{Editor, EditorEvent};
use flux_base::i18n::tr;
use flux_base::icons::IconName;
use flux_base::theme::Theme;
use flux_base::{components as ui, motion};

/// How many leading characters are checked for NUL to call the working copy binary.
const BINARY_PROBE: usize = 8000;

impl EventEmitter<DiffViewEvent> for DiffView {}

impl DiffView {
    pub fn new(
        path: PathBuf,
        git: Entity<GitStore>,
        working: Option<Entity<Editor>>,
        owns_working: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut view = Self::build(path, git, working, owns_working, None, window, cx);
        view.binary |= view.has_no_text();
        view.reload_base(window, cx);
        view.load_pictures(cx);
        view
    }

    /// A comparison of two revisions, or of a revision and the working copy (`working` — the file's
    /// editor, for a working copy side). The HEAD diff is [`Self::new`].
    #[allow(clippy::too_many_arguments)]
    pub fn compare(
        path: PathBuf,
        repo: usize,
        left: DiffSide,
        right: DiffSide,
        git: Entity<GitStore>,
        working: Option<Entity<Editor>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let on_working_copy = right == DiffSide::WorkingCopy;
        let compare = Compare {
            repo,
            left,
            right,
            right_state: if on_working_copy {
                RightState::Ready
            } else {
                RightState::Loading
            },
        };
        let working = working.filter(|_| on_working_copy);
        let mut view = Self::build(path, git, working, false, Some(compare), window, cx);
        view.binary |= on_working_copy && view.has_no_text();
        view.load_comparison(window, cx);
        view.load_pictures(cx);
        view
    }

    /// The working copy is there and has no editor: what is in it isn't text.
    fn has_no_text(&self) -> bool {
        self.working.is_none() && self.path.exists()
    }

    pub(in crate::ui::diff) fn build(
        path: PathBuf,
        git: Entity<GitStore>,
        working: Option<Entity<Editor>>,
        owns_working: bool,
        compare: Option<Compare>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        // A commit, a checkout or the first status (a new file is known by it) may change the HEAD
        // side. A comparison's revisions are read once.
        let mut subscriptions = vec![cx.observe_in(&git, window, |this, _, window, cx| {
            if this.compare.is_none() && this.proposal.is_none() {
                this.reload_base(window, cx)
            }
            this.load_pictures(cx);
        })];
        let mut binary = false;
        if let Some(editor) = &working {
            subscriptions.push(cx.subscribe_in(
                editor,
                window,
                |this, editor, event: &EditorEvent, window, cx| {
                    if *event == EditorEvent::Edited {
                        this.right_edited(editor, window, cx);
                    }
                },
            ));
            binary = editor
                .read(cx)
                .document
                .text()
                .chars()
                .take(BINARY_PROBE)
                .any(|c| c == '\0');
        }
        // The file's editor may outlive this view: it keeps nothing of it.
        let id = cx.entity_id();
        subscriptions.push(cx.on_release(move |this, cx| {
            if let Some(editor) = &this.working {
                editor.update(cx, |editor, cx| {
                    editor.forget_view(id);
                    cx.notify();
                });
            }
        }));
        Self {
            key: canonical(&path),
            path,
            git,
            base: Base::Loading,
            new_file: false,
            base_editor: None,
            working,
            binary,
            pictures: Pictures::default(),
            owns_working,
            model: None,
            computing: None,
            stale: false,
            unified: cx
                .try_global::<UnifiedByChoice>()
                .is_some_and(|choice| choice.0),
            brief: false,
            unified_editor: None,
            unified_text: None,
            rows: Rc::default(),
            opened: Vec::new(),
            current: 0,
            caret: None,
            caret_moved: false,
            top: Some(0),
            forward: false,
            driver: Side::Right,
            synced: None,
            reverted: None,
            edited: false,
            switched: None,
            looks: Rc::default(),
            narrow: false,
            compare,
            proposal: None,
            focus_handle: cx.focus_handle(),
            _subscriptions: subscriptions,
        }
    }

    /// The sides of a comparison; `None` — the HEAD diff.
    pub fn compares(&self) -> Option<(&DiffSide, &DiffSide)> {
        self.compare
            .as_ref()
            .map(|compare| (&compare.left, &compare.right))
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The working copy's editor — in a comparison of two revisions, the right side's read-only
    /// one.
    pub fn working(&self) -> Option<&Entity<Editor>> {
        self.working.as_ref()
    }

    /// The editor of the file in the working tree, if a side shows it: the status bar shows its
    /// position; a comparison of two revisions has none (its right side is a pathless read-only
    /// editor).
    pub fn working_copy(&self) -> Option<&Entity<Editor>> {
        let on_working_copy = self
            .compare
            .as_ref()
            .is_none_or(|compare| compare.right == DiffSide::WorkingCopy);
        // A proposal's right side is Claude's text, not the file.
        self.working
            .as_ref()
            .filter(|_| on_working_copy && self.proposal.is_none())
    }

    /// Whether closing the viewer must take care of the working copy's unsaved changes.
    pub fn owns_working(&self) -> bool {
        self.owns_working
    }

    pub fn set_owns_working(&mut self, owns: bool) {
        self.owns_working = owns;
    }

    /// A small diff beside a list of files: unified whatever the others look like, and only the file's name over it.
    pub fn show_brief(&mut self) {
        self.unified = true;
        self.brief = true;
    }

    /// The tab's label: the file name; a comparison adds what it compares ("main.rs (main ↔
    /// feature/x)"; with the working copy only the revision: "main.rs (feature/x)").
    pub fn title(&self) -> SharedString {
        let name = self.file_name();
        match self.proposal.as_ref().map(|proposal| &proposal.owner) {
            Some(ProposalOwner::Claude { agent, .. }) => return format!("{name} — {agent}").into(),
            Some(ProposalOwner::Plugin(plugin)) => {
                return match &plugin.title {
                    Some(title) => title.clone(),
                    None => format!("{name} — {}", plugin.name).into(),
                };
            }
            None => {}
        }
        match &self.compare {
            Some(compare) if compare.right == DiffSide::WorkingCopy => {
                format!("{name} ({})", short_label(&compare.left, 20)).into()
            }
            // A stash's file against the commit the stash was made on: the captions tell the rest.
            Some(compare) if is_stash_pair(&compare.left, &compare.right) => {
                format!("{name} ({})", tr("stash")).into()
            }
            Some(compare) => format!(
                "{name} ({} ↔ {})",
                short_label(&compare.left, 14),
                short_label(&compare.right, 14)
            )
            .into(),
            None => name.into(),
        }
    }

    /// The right side changed, here or in the file's own tab.
    fn right_edited(
        &mut self,
        editor: &Entity<Editor>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let read = editor.read(cx);
        // A later edit ends a revert's fade: its lines may be anywhere now.
        let text = read.document.text();
        if self
            .reverted
            .as_ref()
            .is_some_and(|reverted| reverted.text != *text)
        {
            self.reverted = None;
        }
        let here = read.host == Some(cx.entity_id()) && read.focus_handle.is_focused(window);
        self.edited |= here;
        self.recompute(window, cx);
    }

    /// What there is to say instead of the texts.
    fn note(&self) -> Option<(IconName, &'static str, &'static str)> {
        let unreadable = || {
            self.compare
                .as_ref()
                .is_some_and(|compare| compare.right_state == RightState::Unreadable)
        };
        if self.binary {
            let title = match self.new_file {
                true => tr("Binary file"),
                false => tr("Binary files differ"),
            };
            return Some((
                IconName::Image,
                title,
                tr("The contents can’t be compared line by line."),
            ));
        }
        if matches!(self.base, Base::Unreadable) || unreadable() {
            return Some((
                IconName::Image,
                tr("The contents can’t be compared"),
                tr("The file is binary or too large."),
            ));
        }
        if matches!(self.base, Base::NoRepository) {
            return Some((IconName::Info, tr("Not in a Git repository"), ""));
        }
        let both = self.base_editor.is_some() && self.working.is_some();
        let same = self
            .fresh_model()
            .is_some_and(|model| model.hunks.is_empty());
        // After an edit here ⌘Z has to reach the text.
        (both && same && !self.edited && self.reverted.is_none()).then(|| {
            (
                IconName::CheckCircle,
                tr("No differences"),
                tr("The sides have the same contents."),
            )
        })
    }

    fn render_texts(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        if self.unified {
            self.ensure_unified(window, cx);
        }
        let shown = self.shown_now(window, cx);
        match self.unified {
            true => self.render_unified(shown, cx),
            false => {
                self.choose_driver(cx);
                self.render_sides(shown, cx)
            }
        }
    }
}

impl Focusable for DiffView {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        // A note or pictures stand instead of the texts: the keyboard has nowhere else to be.
        if self.is_picture() || self.note().is_some() {
            return self.focus_handle.clone();
        }
        if self.unified
            && let Some(editor) = &self.unified_editor
        {
            return editor.focus_handle(cx);
        }
        match (&self.working, &self.base_editor) {
            (Some(editor), _) | (None, Some(editor)) => editor.focus_handle(cx),
            (None, None) => self.focus_handle.clone(),
        }
    }
}

impl Render for DiffView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ui = Theme::ui(cx);
        // The fades that have ended are dropped: no frames once nothing moves.
        self.reverted
            .take_if(|reverted| !motion::running(reverted.since, motion::FADE));
        let picture = self.is_picture();
        let note = self.note().filter(|_| !picture);
        self.keep_keyboard(picture || note.is_some(), window, cx);
        let body = match note {
            Some((glyph, title, detail)) => ui::empty_state(glyph, title, detail, ui)
                .flex_1()
                .into_any_element(),
            None if picture => self.render_pictures(window, cx),
            None if self.model.is_none() => div().flex_1().into_any_element(),
            None => self.render_texts(window, cx),
        };
        // Side by side ↔ unified: the new body fades in.
        let body = match self.switched {
            Some(since) if motion::running(since, motion::FADE) => div()
                .flex_1()
                .min_h_0()
                .flex()
                .flex_col()
                .opacity(motion::animate(since, motion::FADE, window))
                .child(body)
                .into_any_element(),
            _ => {
                self.switched = None;
                body
            }
        };
        div()
            .key_context("DiffView")
            .track_focus(&self.focus_handle)
            .size_full()
            .flex()
            .flex_col()
            .on_action(cx.listener(|this, _: &NextDifference, window, cx| {
                this.go_to_difference(true, window, cx)
            }))
            .on_action(cx.listener(|this, _: &PreviousDifference, window, cx| {
                this.go_to_difference(false, window, cx)
            }))
            .on_action(
                cx.listener(|this, _: &RevertChange, window, cx| this.revert_current(window, cx)),
            )
            .on_action(cx.listener(|this, _: &RollbackFile, _, cx| this.roll_back_file(cx)))
            .on_action(cx.listener(|this, _: &ToggleUnified, window, cx| {
                this.set_unified(!this.unified, window, cx)
            }))
            .on_action(
                cx.listener(|this, _: &JumpToSource, window, cx| this.jump_to_source(window, cx)),
            )
            .when(self.proposal.is_some(), |view| {
                view.on_action(
                    cx.listener(|this, _: &AcceptProposal, _, cx| this.accept_proposal(cx)),
                )
                .on_action(cx.listener(|this, _: &RejectProposal, _, cx| this.reject_proposal(cx)))
                // The proposal isn't a file of its own: ⌘S must not ask where to save it.
                .capture_action(cx.listener(|_, _: &crate::Save, _, cx| cx.stop_propagation()))
            })
            .children(self.render_proposal_banner(window, cx))
            .child(self.render_toolbar(window, cx))
            .when(picture || self.comparable() && !self.brief, |view| {
                view.child(self.render_captions(cx))
            })
            .child(body)
    }
}
