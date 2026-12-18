use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::time::Instant;

use flux_core::Document;
use flux_core::text::line_start;
use flux_git::{FileStatus, Hunk, HunkKind};
use gpui::prelude::*;
use gpui::{
    AnyElement, App, ClickEvent, Context, Entity, EventEmitter, FocusHandle, Focusable, Hsla,
    Render, ScrollWheelEvent, SharedString, Task, Window, canvas, div, point, px,
};

use crate::agents::session::{ClaudeSession, SessionEvent};
use crate::base::icons::{IconName, icon};
use crate::base::theme::{self, Theme, UiColors};
use crate::base::{components as ui, motion};
use crate::editor::api::{DiffSide, DiffViewEvent, PluginProposal, PluginProposalAnswer};
use crate::editor::ui::diff::{
    AcceptProposal, BandGeometry, Base, Compare, Decorations, DiffModel, DiffView, JumpToSource,
    NextDifference, PreviousDifference, Proposal, ProposalOwner, RejectProposal, RevertChange,
    Reverted, RevisionText, RightState, Side, ToggleUnified, UnifiedLine, block, block_colors,
    build_unified, canonical, char_of_line, compute_model, cursor_line, faded, follow,
    is_stash_pair, line_ranges, map_line, max_scroll, missing_note, move_cursor, normalize, note,
    paint_band, replace_text, revision_text, set_scroll, short_label, unified_gutter, word_ranges,
};
use crate::editor::{self, Editor, EditorEvent};
use crate::git::GitStore;
use crate::i18n::{tr, trf};
use crate::workspace::Location;

/// The toolbar above the sides, and the captions under it.
const TOOLBAR_HEIGHT: f32 = 36.;

const CAPTION_HEIGHT: f32 = 24.;

/// The strip between the sides: the connectors, the revert arrows, the commit checkboxes.
const DIVIDER_WIDTH: f32 = 40.;

pub(in crate::editor::ui::diff) const DIVIDER_BUTTON: f32 = 16.;

/// How many leading characters are checked for NUL to call the working copy binary.
const BINARY_PROBE: usize = 8000;

/// What Claude is told when the user rejects a proposal in its diff: the turn stops.
const REJECTED: &str =
    "The user rejected this edit. Stop and wait for the user to tell you how to proceed.";

impl EventEmitter<DiffViewEvent> for DiffView {}

impl EventEmitter<PluginProposalAnswer> for DiffView {}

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
        view.reload_base(window, cx);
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
        view.load_comparison(window, cx);
        view
    }

    fn build(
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
        })];
        let mut binary = false;
        if let Some(editor) = &working {
            subscriptions.push(
                cx.subscribe(editor, |this, editor, event: &EditorEvent, cx| {
                    if *event == EditorEvent::Edited {
                        // A later edit ends a revert's fade: its lines may be anywhere now.
                        let text = editor.read(cx).document.text();
                        if this
                            .reverted
                            .as_ref()
                            .is_some_and(|reverted| reverted.text != *text)
                        {
                            this.reverted = None;
                        }
                        this.recompute(cx);
                    }
                }),
            );
            binary = editor
                .read(cx)
                .document
                .text()
                .chars()
                .take(BINARY_PROBE)
                .any(|c| c == '\0');
        }
        Self {
            key: canonical(&path),
            path,
            git,
            base: Base::Loading,
            new_file: false,
            base_editor: None,
            working,
            binary,
            owns_working,
            model: None,
            computing: None,
            stale: false,
            unified: false,
            unified_editor: None,
            unified_text: None,
            driver: Side::Right,
            synced: None,
            reverted: None,
            switched: None,
            compare,
            proposal: None,
            focus_handle: cx.focus_handle(),
            _subscriptions: subscriptions,
        }
    }

    /// An edit an agent proposes (`request` of `session`): `original` — the file now (`None` — it
    /// doesn't exist yet), `proposed` — the text after the edit, on the right in an editor of its own.
    #[allow(clippy::too_many_arguments)]
    pub fn proposal(
        path: PathBuf,
        original: Option<String>,
        proposed: String,
        session: Entity<ClaudeSession>,
        request: String,
        git: Entity<GitStore>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let agent_id = session.read(cx).agent_id().as_str().to_string();
        let descriptor = crate::base::agent_registry::descriptor(&agent_id, cx);
        let owner = ProposalOwner::Claude {
            session: session.clone(),
            request: request.clone(),
            agent: descriptor
                .as_ref()
                .map_or_else(|| agent_id.clone(), |d| d.name.clone())
                .into(),
            glyph: descriptor.as_ref().map_or(IconName::Claude, |d| {
                crate::base::icons::agent_icon_name(&d.icon)
            }),
        };
        let mut view = Self::proposal_view(path, original, proposed, owner, git, window, cx);
        let subscription = cx.subscribe(&session, {
            let request = request.clone();
            move |this, _, event: &SessionEvent, cx| {
                let gone = match event {
                    SessionEvent::PendingRemoved(id) => *id == request,
                    SessionEvent::Exited => true,
                    _ => false,
                };
                if gone {
                    this.close_proposal(cx);
                }
            }
        });
        view._subscriptions.push(subscription);
        view
    }

    /// An edit a plugin proposes (part 8.2): `original` — the file now (the open document's text;
    /// `None` — it doesn't exist yet), `proposed` — the text after the edit, on the right in an
    /// editor of its own. The answer goes out as [`PluginProposalAnswer`].
    pub fn plugin_proposal(
        original: Option<String>,
        proposed: String,
        proposal: PluginProposal,
        git: Entity<GitStore>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let path = proposal.path.clone();
        let owner = ProposalOwner::Plugin(proposal);
        Self::proposal_view(path, original, proposed, owner, git, window, cx)
    }

    /// The view of a proposal: the file on the left, the proposed text on the right.
    fn proposal_view(
        path: PathBuf,
        original: Option<String>,
        proposed: String,
        owner: ProposalOwner,
        git: Entity<GitStore>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let right = cx.new(|cx| {
            let mut editor = Editor::new(Document::from_text(&proposed), window, cx);
            editor.set_highlight_path(&path, cx);
            editor
        });
        let mut view = Self::build(path, git, Some(right), false, None, window, cx);
        view.proposal = Some(Proposal {
            owner,
            proposed,
            done: false,
            answered: false,
        });
        let base = match original.as_deref() {
            Some(text) if text.contains('\r') => normalize(text),
            Some(text) => text.to_string(),
            None => String::new(),
        };
        view.apply_base(Base::Text(base.into()), original.is_none(), window, cx);
        view
    }

    /// Whether this is a proposal (Claude's or a plugin's), not a diff of the file's changes: ⌘D
    /// opens its own tab.
    pub fn is_proposal(&self) -> bool {
        self.proposal.is_some()
    }

    /// Whether this is the proposal of the question `request` of `session`.
    pub fn is_proposal_of(&self, session: &Entity<ClaudeSession>, request: &str) -> bool {
        self.proposal.as_ref().is_some_and(|proposal| {
            matches!(&proposal.owner, ProposalOwner::Claude { session: owner, request: asked, .. }
                if owner == session && asked == request)
        })
    }

    /// The plugin's proposal this view shows, if it is one.
    pub fn proposed_by_plugin(&self) -> Option<&PluginProposal> {
        match &self.proposal.as_ref()?.owner {
            ProposalOwner::Plugin(proposal) => Some(proposal),
            ProposalOwner::Claude { .. } => None,
        }
    }

    /// The plugin's proposal, if it wasn't answered here: closing the tab answers it `closed`.
    pub fn unanswered_plugin_proposal(&self) -> Option<PluginProposal> {
        let proposal = self
            .proposal
            .as_ref()
            .filter(|proposal| !proposal.answered)?;
        match &proposal.owner {
            ProposalOwner::Plugin(proposal) => Some(proposal.clone()),
            ProposalOwner::Claude { .. } => None,
        }
    }

    /// The mark of a proposal's tab: Claude's, or the plugins' puzzle piece.
    pub fn proposal_icon(&self) -> Option<IconName> {
        Some(match self.proposal.as_ref()?.owner {
            ProposalOwner::Claude { glyph, .. } => glyph,
            ProposalOwner::Plugin(_) => IconName::Puzzle,
        })
    }

    /// The plugin withdrew its proposal: the tab closes (the plugin is answered `closed`).
    pub fn withdraw_proposal(&mut self, cx: &mut Context<Self>) {
        self.close_proposal(cx);
    }

    /// The plugin stopped: the tab closes, and nobody is told.
    pub fn drop_proposal(&mut self, cx: &mut Context<Self>) {
        if let Some(proposal) = &mut self.proposal {
            proposal.answered = true;
        }
        self.close_proposal(cx);
    }

    /// Accept: the right side — the proposal as it is, or as the user changed it — answers the
    /// question.
    fn accept_proposal(&mut self, cx: &mut Context<Self>) {
        let (Some(proposal), Some(right)) = (&self.proposal, &self.working) else {
            return;
        };
        if proposal.done {
            return;
        }
        let text = right.read(cx).document.text().to_string();
        if let ProposalOwner::Plugin(plugin) = &proposal.owner {
            let plugin = plugin.clone();
            return self.answer_plugin(plugin, Some(text), cx);
        }
        let answer = if text == proposal.proposed {
            flux_agent::Answer::Allow {
                remember: Vec::new(),
            }
        } else {
            flux_agent::Answer::Edit {
                text,
                remember: Vec::new(),
            }
        };
        self.answer_proposal(answer, cx);
    }

    fn reject_proposal(&mut self, cx: &mut Context<Self>) {
        if let Some(Proposal {
            owner: ProposalOwner::Plugin(plugin),
            ..
        }) = &self.proposal
        {
            let plugin = plugin.clone();
            return self.answer_plugin(plugin, None, cx);
        }
        self.answer_proposal(
            flux_agent::Answer::Deny {
                message: REJECTED.to_string(),
                interrupt: true,
            },
            cx,
        );
    }

    fn answer_proposal(&mut self, answer: flux_agent::Answer, cx: &mut Context<Self>) {
        let Some(proposal) = &self.proposal else {
            return;
        };
        if proposal.done {
            return;
        }
        let ProposalOwner::Claude {
            session, request, ..
        } = &proposal.owner
        else {
            return;
        };
        let (session, request) = (session.clone(), request.clone());
        session.update(cx, |session, cx| session.answer(&request, answer, cx));
        self.close_proposal(cx);
    }

    /// A plugin's proposal is answered: the answer goes out, the tab closes.
    fn answer_plugin(
        &mut self,
        plugin: PluginProposal,
        accepted: Option<String>,
        cx: &mut Context<Self>,
    ) {
        let Some(proposal) = &mut self.proposal else {
            return;
        };
        if proposal.done {
            return;
        }
        proposal.answered = true;
        cx.emit(PluginProposalAnswer {
            proposal: plugin,
            accepted,
        });
        self.close_proposal(cx);
    }

    /// The question is over: the tab closes (once).
    fn close_proposal(&mut self, cx: &mut Context<Self>) {
        if let Some(proposal) = &mut self.proposal
            && !proposal.done
        {
            proposal.done = true;
            cx.emit(DiffViewEvent::Close);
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

    /// The tab's label: the file name; a comparison adds what it compares ("main.rs (main ↔
    /// feature/x)"; with the working copy only the revision: "main.rs (feature/x)").
    pub fn title(&self) -> SharedString {
        let name = self
            .path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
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

    // --- A comparison's sides ---

    /// Reads the revisions of a comparison in the background.
    fn load_comparison(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(compare) = &self.compare else {
            return;
        };
        let repo = compare.repo;
        let left = self.read_side(repo, &compare.left.clone(), cx);
        cx.spawn_in(window, async move |this, cx| {
            let text = left.await;
            this.update_in(cx, |this, window, cx| this.set_left(text, window, cx))
                .ok();
        })
        .detach();
        if let Some(compare) = &self.compare
            && compare.right != DiffSide::WorkingCopy
        {
            let right = self.read_side(repo, &compare.right.clone(), cx);
            cx.spawn_in(window, async move |this, cx| {
                let text = right.await;
                this.update_in(cx, |this, window, cx| this.set_right(text, window, cx))
                    .ok();
            })
            .detach();
        }
    }

    /// A side's content: a revision from git, the working copy from disk (a left side only).
    fn read_side(
        &self,
        repo: usize,
        side: &DiffSide,
        cx: &mut Context<Self>,
    ) -> Task<RevisionText> {
        match side {
            DiffSide::Revision { rev, path, .. } => self
                .git
                .update(cx, |git, cx| git.read_revision(repo, rev, path, cx)),
            DiffSide::WorkingCopy => {
                let path = self.path.clone();
                cx.background_spawn(async move { revision_text(std::fs::read(&path).ok()) })
            }
            DiffSide::Text { text, .. } => Task::ready(match text {
                Some(text) => RevisionText::Text(text.clone()),
                None => RevisionText::Missing,
            }),
        }
    }

    /// The left side of a comparison arrived.
    fn set_left(&mut self, text: RevisionText, window: &mut Window, cx: &mut Context<Self>) {
        let (base, new_file) = match text {
            RevisionText::Text(text) if text.contains('\r') => {
                (Base::Text(normalize(&text).into()), false)
            }
            RevisionText::Text(text) => (Base::Text(text), false),
            // The file isn't there: everything on the right is new.
            RevisionText::Missing => (Base::Text("".into()), true),
            RevisionText::Unreadable => (Base::Unreadable, false),
        };
        self.apply_base(base, new_file, window, cx);
    }

    /// The right side of a comparison (a revision) arrived: a read-only editor with its text.
    fn set_right(&mut self, text: RevisionText, window: &mut Window, cx: &mut Context<Self>) {
        let Some(compare) = &mut self.compare else {
            return;
        };
        compare.right_state = match &text {
            RevisionText::Text(_) => RightState::Ready,
            RevisionText::Missing => RightState::Missing,
            RevisionText::Unreadable => RightState::Unreadable,
        };
        if let RevisionText::Text(text) = text {
            let path = self.path.clone();
            self.working = Some(cx.new(|cx| {
                let mut editor = Editor::new(Document::from_text(&text), window, cx);
                editor.set_highlight_path(&path, cx);
                editor.read_only = true;
                editor
            }));
            self.synced = None;
        }
        self.recompute(cx);
        cx.notify();
    }

    /// The caption of a side.
    fn side_caption(side: &DiffSide) -> String {
        match side {
            DiffSide::Revision { label, .. } | DiffSide::Text { label, .. } => label.clone(),
            DiffSide::WorkingCopy => tr("Working copy").to_string(),
        }
    }

    /// Whether F4 has a file to open: the working copy is on the right, or the file exists in the
    /// working tree (a comparison of revisions opens the file as it is now).
    fn can_jump(&self) -> bool {
        if self.proposal.is_some() {
            return self.path.exists();
        }
        match &self.compare {
            None => self.working.is_some(),
            Some(compare) if compare.right == DiffSide::WorkingCopy => self.working.is_some(),
            Some(_) => self.path.exists(),
        }
    }

    /// Whether the blocks get revert arrows: the right side is the working copy, or a proposal
    /// (the arrow rejects that change).
    fn can_revert(&self) -> bool {
        self.working_copy().is_some() || (self.is_proposal() && self.working.is_some())
    }

    /// The right side of a comparison is still being read.
    fn right_loading(&self) -> bool {
        self.compare
            .as_ref()
            .is_some_and(|compare| compare.right_state == RightState::Loading)
    }

    // --- The HEAD side ---

    /// Asks the hub for the HEAD version (it keeps it per HEAD: a repeated ask is free).
    fn reload_base(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let key = self.key.clone();
        let read = self.git.update(cx, |git, cx| git.base_text(&key, cx));
        cx.spawn_in(window, async move |this, cx| {
            let base = read.await;
            this.update_in(cx, |this, window, cx| this.set_base(base, window, cx))
                .ok();
        })
        .detach();
    }

    fn set_base(&mut self, text: Option<Arc<str>>, window: &mut Window, cx: &mut Context<Self>) {
        let git = self.git.read(cx);
        let repo = git.repo_for(&self.key);
        let head_known = repo.is_some_and(|repo| repo.status.branch.oid.is_some());
        let (base, new_file) = match text {
            Some(text) if text.contains('\r') => (Base::Text(normalize(&text).into()), false),
            Some(text) => (Base::Text(text), false),
            None if repo.is_none() && git.is_discovering() => (Base::Loading, false),
            None if repo.is_none() => (Base::NoRepository, false),
            None => match git.status_of(&self.key) {
                Some(FileStatus::Untracked | FileStatus::Added) => (Base::Text("".into()), true),
                // Before the first status, a new file looks like any other.
                _ if !head_known => (Base::Loading, false),
                Some(_) => (Base::Unreadable, false),
                None => (Base::Unreadable, false),
            },
        };
        self.apply_base(base, new_file, window, cx);
    }

    /// The left side changed: its read-only editor follows, and the blocks are computed again.
    fn apply_base(
        &mut self,
        base: Base,
        new_file: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let same = match (&self.base, &base) {
            (Base::Text(old), Base::Text(new)) => Arc::ptr_eq(old, new) || old == new,
            (Base::Loading, Base::Loading)
            | (Base::Unreadable, Base::Unreadable)
            | (Base::NoRepository, Base::NoRepository) => true,
            _ => false,
        };
        if same && self.new_file == new_file {
            return;
        }
        self.base = base;
        self.new_file = new_file;
        let text = match &self.base {
            Base::Text(text) if !new_file => Some(text.clone()),
            _ => None,
        };
        match (text, self.base_editor.clone()) {
            (Some(text), Some(editor)) => replace_text(&editor, &text, cx),
            (Some(text), None) => {
                let path = self.path.clone();
                self.base_editor = Some(cx.new(|cx| {
                    let mut editor = Editor::new(Document::from_text(&text), window, cx);
                    editor.set_highlight_path(&path, cx);
                    editor.read_only = true;
                    editor
                }));
                self.synced = None;
            }
            (None, _) => {
                self.base_editor = None;
                self.synced = None;
            }
        }
        self.recompute(cx);
        cx.notify();
    }

    // --- The diff ---

    /// Diffs the texts in the background; the latest result is drawn.
    fn recompute(&mut self, cx: &mut Context<Self>) {
        if self.right_loading() {
            return;
        }
        let Base::Text(base) = &self.base else {
            self.model = None;
            return;
        };
        if self.computing.is_some() {
            self.stale = true;
            return;
        }
        let base = base.clone();
        let text = self
            .working
            .as_ref()
            .map(|editor| editor.read(cx).document.text().to_string())
            .unwrap_or_default();
        let run = cx.background_spawn(async move {
            let text: Arc<str> = match text.contains('\r') {
                true => normalize(&text).into(),
                false => text.into(),
            };
            compute_model(base, text)
        });
        self.computing = Some(cx.spawn(async move |this, cx| {
            let model = run.await;
            this.update(cx, |this, cx| {
                this.computing = None;
                this.model = Some(Rc::new(model));
                if this.stale {
                    this.stale = false;
                    this.recompute(cx);
                }
                cx.notify();
            })
            .ok();
        }));
    }

    /// The model, if it is of the current texts (nothing changed since it was computed).
    fn fresh_model(&self) -> Option<Rc<DiffModel>> {
        self.model
            .clone()
            .filter(|_| self.computing.is_none() && !self.stale)
    }

    /// Whether the files can be shown side by side or unified at all.
    fn comparable(&self) -> bool {
        matches!(self.base, Base::Text(_)) && !self.binary
    }

    // --- Navigation ---

    /// F7 / ⇧F7: the cursor goes to the next / previous block after (before) the cursor of the
    /// focused side, and both sides show it.
    fn go_to_difference(&mut self, forward: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(model) = self.model.clone() else {
            return;
        };
        if model.hunks.is_empty() {
            return;
        }
        if self.unified {
            return self.go_to_unified_difference(forward, window, cx);
        }
        let left_focused = self
            .base_editor
            .as_ref()
            .is_some_and(|editor| editor.focus_handle(cx).is_focused(window));
        let (editor, from_old) = match (&self.working, &self.base_editor) {
            (Some(working), _) if !left_focused => (working.clone(), false),
            (_, Some(base)) => (base.clone(), true),
            (Some(working), None) => (working.clone(), false),
            (None, None) => return,
        };
        let line = cursor_line(&editor, cx) as u32;
        let start = |hunk: &Hunk| {
            if from_old {
                hunk.old.start
            } else {
                hunk.new.start
            }
        };
        let target = if forward {
            model.hunks.iter().position(|hunk| start(hunk) > line)
        } else {
            model.hunks.iter().rposition(|hunk| start(hunk) < line)
        };
        if let Some(index) = target {
            let hunk = model.hunks[index].clone();
            for (side, line) in [
                (&self.base_editor, hunk.old.start),
                (&self.working, hunk.new.start),
            ] {
                if let Some(editor) = side {
                    move_cursor(editor, line as usize, cx);
                }
            }
            self.driver = if from_old { Side::Left } else { Side::Right };
            cx.notify();
        }
    }

    fn go_to_unified_difference(
        &mut self,
        forward: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.ensure_unified(window, cx);
        let (Some(editor), Some((_, unified))) = (&self.unified_editor, &self.unified_text) else {
            return;
        };
        let line = cursor_line(editor, cx);
        let target = if forward {
            unified.hunk_starts.iter().find(|start| **start > line)
        } else {
            unified
                .hunk_starts
                .iter()
                .rev()
                .find(|start| **start < line)
        };
        if let Some(target) = target {
            move_cursor(editor, *target, cx);
        }
    }

    /// F4: the file in its own tab, at the cursor's line (a HEAD line — where it is in the working
    /// copy).
    fn jump_to_source(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.can_jump() {
            return;
        }
        let model = self.model.clone();
        let hunks: &[Hunk] = model.as_ref().map_or(&[], |model| &model.hunks);
        // A proposal: the file is the left side; a line of the proposal goes where it would be in
        // the file.
        if self.proposal.is_some() && !self.unified {
            let line = match (&self.base_editor, &self.working) {
                (Some(base), _) if base.focus_handle(cx).is_focused(window) => {
                    cursor_line(base, cx)
                }
                (_, Some(right)) => {
                    map_line(hunks, cursor_line(right, cx) as f32, false).floor() as usize
                }
                _ => 0,
            };
            cx.emit(DiffViewEvent::OpenFile(Location {
                path: self.path.clone(),
                line,
                start: 0,
                end: 0,
            }));
            return;
        }
        let (line, column) = if self.unified {
            match (&self.unified_editor, &self.unified_text) {
                (Some(editor), Some((_, unified))) => (
                    unified.new_line_of(cursor_line(editor, cx), hunks) as usize,
                    0,
                ),
                _ => (0, 0),
            }
        } else {
            match &self.base_editor {
                Some(base) if base.focus_handle(cx).is_focused(window) => {
                    let line = cursor_line(base, cx) as f32;
                    (map_line(hunks, line, true).floor() as usize, 0)
                }
                _ => {
                    let working = self.working.as_ref().expect("checked above").read(cx);
                    let text = working.document.text();
                    let head = working.document.selection().primary().head;
                    let line = text.char_to_line(head);
                    (line, head - line_start(text, line))
                }
            }
        };
        cx.emit(DiffViewEvent::OpenFile(Location {
            path: self.path.clone(),
            line,
            start: column,
            end: column,
        }));
    }

    /// Switches between side by side and unified, keeping the place: the top line of one view is
    /// the top line of the other.
    fn set_unified(&mut self, unified: bool, window: &mut Window, cx: &mut Context<Self>) {
        if unified == self.unified || !self.comparable() {
            return;
        }
        let lh = theme::LINE_HEIGHT;
        self.unified = unified;
        self.switched = motion::enabled().then(Instant::now);
        if unified {
            self.ensure_unified(window, cx);
            let top = self
                .working
                .as_ref()
                .map_or(0., |editor| editor.read(cx).scroll.y / lh);
            if let (Some(editor), Some((_, text))) = (&self.unified_editor, &self.unified_text) {
                let line = text.line_of_new(top.floor() as u32);
                editor.update(cx, |editor, _| {
                    editor.scroll.y = line as f32 * lh;
                    editor.autoscroll = None;
                });
                window.focus(&editor.focus_handle(cx));
            }
        } else {
            let line = match (&self.unified_editor, &self.unified_text, &self.model) {
                (Some(editor), Some((_, text)), Some(model)) => {
                    let top = (editor.read(cx).scroll.y / lh).floor() as usize;
                    Some(text.new_line_of(top, &model.hunks))
                }
                _ => None,
            };
            if let Some(working) = &self.working {
                if let Some(line) = line {
                    working.update(cx, |editor, _| {
                        editor.scroll.y = line as f32 * lh;
                        editor.autoscroll = None;
                    });
                }
                window.focus(&working.focus_handle(cx));
            }
            self.synced = None;
            self.driver = Side::Right;
        }
        cx.notify();
    }

    /// The unified text's editor follows the latest model.
    fn ensure_unified(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(model) = self.model.clone() else {
            return;
        };
        if self
            .unified_text
            .as_ref()
            .is_some_and(|(built, _)| Rc::ptr_eq(built, &model))
        {
            return;
        }
        let unified = Rc::new(build_unified(&model.base, &model.text, &model.hunks));
        match &self.unified_editor {
            Some(editor) => replace_text(editor, &unified.text, cx),
            None => {
                let path = self.path.clone();
                let text = unified.text.clone();
                self.unified_editor = Some(cx.new(|cx| {
                    let mut editor = Editor::new(Document::from_text(&text), window, cx);
                    editor.set_highlight_path(&path, cx);
                    editor.read_only = true;
                    // No gutter of its own: the viewer draws both versions' line numbers.
                    editor.message = Some(SharedString::default());
                    editor
                }));
            }
        }
        self.unified_text = Some((model, unified));
    }

    // --- Blocks: revert, commit checkboxes ---

    /// The arrow of a block: its HEAD lines replace its working copy lines (one undo step).
    fn revert(&mut self, index: usize, cx: &mut Context<Self>) {
        if !self.can_revert() {
            return;
        }
        let (Some(model), Some(working)) = (self.fresh_model(), self.working.clone()) else {
            return;
        };
        let Some(hunk) = model.hunks.get(index).cloned() else {
            return;
        };
        let old = block(&model.base, &line_ranges(&model.base), &hunk.old).to_string();
        let reverted = working.update(cx, |editor, cx| {
            let text = editor.document.text();
            // The model must be of this text: a block of a stale diff would land elsewhere.
            if *normalize(&text.to_string()) != *model.text {
                return None;
            }
            let start = char_of_line(text, hunk.new.start as usize);
            let end = char_of_line(text, hunk.new.end as usize);
            let old = match editor.document.line_ending() {
                "\r\n" => old.replace('\n', "\r\n"),
                _ => old,
            };
            editor.replace_ranges(vec![(start..end, old)], cx);
            Some(editor.document.text().clone())
        });
        // The block fades out where it is rather than snapping off when the diff comes back.
        if let Some(text) = reverted.filter(|_| motion::enabled()) {
            let lines = hunk.old.len() as u32;
            self.reverted = Some(Reverted {
                model,
                index,
                kind: hunk.kind(),
                old: hunk.old.clone(),
                new: hunk.new.start..hunk.new.start + lines,
                text,
                since: Instant::now(),
            });
            cx.notify();
        }
    }

    /// ⌃⌘→: reverts the block under the cursor of the focused side (side by side).
    fn revert_at_cursor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.can_revert() {
            return;
        }
        let Some(model) = self.fresh_model() else {
            return;
        };
        if self.unified {
            return;
        }
        let left = self
            .base_editor
            .as_ref()
            .filter(|editor| editor.focus_handle(cx).is_focused(window));
        let (line, from_old) = match (left, &self.working) {
            (Some(base), _) => (cursor_line(base, cx) as u32, true),
            (None, Some(working)) => (cursor_line(working, cx) as u32, false),
            (None, None) => return,
        };
        let index = model.hunks.iter().position(|hunk| {
            let lines = if from_old { &hunk.old } else { &hunk.new };
            lines.contains(&line) || (lines.is_empty() && lines.start == line)
        });
        if let Some(index) = index {
            self.revert(index, cx);
        }
    }

    /// Whether the blocks get commit checkboxes: a changed tracked file (a new or a deleted one is
    /// committed whole).
    fn has_checkboxes(&self, cx: &App) -> bool {
        self.compare.is_none()
            && self.proposal.is_none()
            && self.working.is_some()
            && !self.new_file
            && matches!(
                self.git.read(cx).status_of(&self.key),
                Some(FileStatus::Modified | FileStatus::Renamed | FileStatus::TypeChanged)
            )
    }

    fn toggle_hunk(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(model) = self.model.clone() else {
            return;
        };
        let Some(hunk) = model.hunks.get(index) else {
            return;
        };
        let key = self.key.clone();
        self.git.update(cx, |git, cx| {
            let included = git.is_hunk_included(&key, hunk);
            git.set_hunk_included(&key, hunk, !included, &model.hunks, cx)
        });
    }

    // --- Scrolling together ---

    /// Side by side: the side that moved alone since the last frame leads, the other one follows,
    /// line by line through the blocks; horizontally, both scroll the same.
    fn sync_scroll(&mut self, cx: &mut Context<Self>) {
        let (Some(left), Some(right), Some(model)) = (
            self.base_editor.clone(),
            self.working.clone(),
            self.model.clone(),
        ) else {
            return;
        };
        // This frame's step of a jump gliding on either side (F7, go to line), taken before the
        // offsets are read: the follower keeps up with the step on screen, not the last frame's
        // (the editor's own render takes it again, only on to "now"). The side that glides moves
        // alone and leads; a follower that had a glide of its own gives it up once it's set here.
        for editor in [&left, &right] {
            editor.update(cx, |editor, _| editor.advance_glide());
        }
        let l = left.read(cx).scroll;
        let r = right.read(cx).scroll;
        let (left_moved, right_moved) = match self.synced {
            Some((last_l, last_r)) => (l.y != last_l.y, r.y != last_r.y),
            // The first frame: the HEAD side comes to where the working copy is.
            None => (false, true),
        };
        if left_moved && !right_moved {
            self.driver = Side::Left;
        } else if right_moved && !left_moved {
            self.driver = Side::Right;
        }
        let (x_left, x_right) = match self.synced {
            Some((last_l, last_r)) if l.x != last_l.x && r.x == last_r.x => (l.x, l.x),
            Some((last_l, last_r)) if r.x != last_r.x && l.x == last_l.x => (r.x, r.x),
            _ => (l.x, r.x),
        };
        if left_moved || right_moved {
            let (left_max, right_max) = (max_scroll(&left, cx), max_scroll(&right, cx));
            // Both sides are as tall; the leader's height as of the last frame.
            let height = |editor: &Entity<Editor>| {
                editor
                    .read(cx)
                    .layout
                    .as_ref()
                    .map_or(0., |layout| f32::from(layout.text_bounds.size.height))
            };
            match self.driver {
                Side::Left => {
                    let y = follow(&model.hunks, l.y, left_max, right_max, height(&left), true);
                    set_scroll(&right, point(x_right, y), cx);
                }
                Side::Right => {
                    let y = follow(
                        &model.hunks,
                        r.y,
                        right_max,
                        left_max,
                        height(&right),
                        false,
                    );
                    set_scroll(&left, point(x_left, y), cx);
                }
            }
        } else if x_left != l.x || x_right != r.x {
            set_scroll(&left, point(x_left, l.y), cx);
            set_scroll(&right, point(x_right, r.y), cx);
        }
        self.synced = Some((left.read(cx).scroll, right.read(cx).scroll));
    }

    // --- Colors ---

    /// The block of `model` a revert's fade draws instead (the diff hasn't come back yet).
    fn reverted_index(&self, model: &Rc<DiffModel>) -> Option<usize> {
        self.reverted
            .as_ref()
            .filter(|reverted| Rc::ptr_eq(&reverted.model, model))
            .map(|reverted| reverted.index)
    }

    /// Hands both sides their colors for this frame.
    fn decorate_sides(&self, window: &Window, cx: &mut Context<Self>) {
        let Some(model) = &self.model else {
            return;
        };
        let ui = Theme::ui(cx);
        // A block just reverted fades out, in place of the stale diff's block.
        let fade = self.reverted.as_ref().map(|reverted| {
            (
                reverted,
                motion::animate(reverted.since, motion::FADE, window),
            )
        });
        let replaced = self.reverted_index(model);
        let mut left = Decorations::default();
        let mut right = Decorations::default();
        let left_text = self
            .base_editor
            .as_ref()
            .map(|editor| editor.read(cx).document.text().clone());
        let right_text = self
            .working
            .as_ref()
            .map(|editor| editor.read(cx).document.text().clone());
        for (index, (hunk, words)) in model.hunks.iter().zip(&model.words).enumerate() {
            if replaced == Some(index) {
                continue;
            }
            let old = hunk.old.start as usize..hunk.old.end as usize;
            let new = hunk.new.start as usize..hunk.new.end as usize;
            match hunk.kind() {
                HunkKind::Added => {
                    right.lines.push((new, ui.diff_added_bg));
                    left.boundaries.push((old.start, ui.diff_added));
                }
                HunkKind::Deleted => {
                    left.lines.push((old, ui.diff_deleted_bg));
                    right.boundaries.push((new.start, ui.diff_deleted));
                }
                HunkKind::Modified => {
                    left.lines.push((old, ui.diff_modified_bg));
                    right.lines.push((new, ui.diff_modified_bg));
                    if let Some(text) = &left_text {
                        left.words.extend(word_ranges(
                            text,
                            hunk.old.start,
                            &words.old,
                            ui.diff_modified_word,
                        ));
                    }
                    if let Some(text) = &right_text {
                        right.words.extend(word_ranges(
                            text,
                            hunk.new.start,
                            &words.new,
                            ui.diff_modified_word,
                        ));
                    }
                }
            }
        }
        if let Some((reverted, t)) = fade {
            let (background, line) = block_colors(reverted.kind, &ui);
            let (background, line) = (faded(background, t), faded(line, t));
            for (decorations, lines) in [(&mut left, &reverted.old), (&mut right, &reverted.new)] {
                if lines.is_empty() {
                    decorations.boundaries.push((lines.start as usize, line));
                } else {
                    let lines = lines.start as usize..lines.end as usize;
                    decorations.lines.push((lines, background));
                }
            }
        }
        if let Some(editor) = &self.base_editor {
            editor.update(cx, |editor, _| {
                editor.frame_decorations = Some(Rc::new(left))
            });
        }
        if let Some(editor) = &self.working {
            editor.update(cx, |editor, _| {
                editor.frame_decorations = Some(Rc::new(right))
            });
        }
    }

    /// Hands the unified editor its colors: HEAD lines gray, new lines green, changed words stronger.
    fn decorate_unified(&self, cx: &mut Context<Self>) {
        let (Some(editor), Some((model, unified))) = (&self.unified_editor, &self.unified_text)
        else {
            return;
        };
        let ui = Theme::ui(cx);
        let text = editor.read(cx).document.text().clone();
        let mut decorations = Decorations::default();
        let mut run: Option<(usize, Hsla)> = None;
        let flush = |run: &mut Option<(usize, Hsla)>, end: usize, decorations: &mut Decorations| {
            if let Some((start, color)) = run.take() {
                decorations.lines.push((start..end, color));
            }
        };
        for (index, line) in unified.lines.iter().enumerate() {
            let color = match line {
                UnifiedLine::Removed { .. } => Some(ui.diff_deleted_bg),
                UnifiedLine::Added { .. } => Some(ui.diff_added_bg),
                UnifiedLine::Context { .. } => None,
            };
            match (color, run) {
                (Some(color), Some((_, current))) if current == color => {}
                (color, _) => {
                    flush(&mut run, index, &mut decorations);
                    run = color.map(|color| (index, color));
                }
            }
        }
        flush(&mut run, unified.lines.len(), &mut decorations);
        for ((hunk, words), start) in model
            .hunks
            .iter()
            .zip(&model.words)
            .zip(&unified.hunk_starts)
        {
            let old_start = *start as u32;
            let new_start = old_start + hunk.old.len() as u32;
            decorations.words.extend(word_ranges(
                &text,
                old_start,
                &words.old,
                ui.diff_deleted_word,
            ));
            decorations.words.extend(word_ranges(
                &text,
                new_start,
                &words.new,
                ui.diff_added_word,
            ));
        }
        editor.update(cx, |editor, _| {
            editor.frame_decorations = Some(Rc::new(decorations))
        });
    }

    // --- Rendering ---

    /// The banner of a proposal: who proposes what, Reject, Accept (⌘↵).
    fn render_proposal_banner(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        let proposal = self.proposal.as_ref()?;
        let ui = Theme::ui(cx);
        let name = self
            .path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        let changed = self
            .working
            .as_ref()
            .is_some_and(|right| *right.read(cx).document.text() != proposal.proposed);
        let accept_keys = ui::shortcut_in(&AcceptProposal, &self.focus_handle, window, cx);
        let (glyph, headline) = match &proposal.owner {
            ProposalOwner::Claude { agent, glyph, .. } => {
                (*glyph, trf("{0} proposes changes to {1}", &[agent, &name]))
            }
            ProposalOwner::Plugin(plugin) => (
                IconName::Puzzle,
                trf("{0} proposes changes to {1}", &[&plugin.name, &name]),
            ),
        };
        Some(
            div()
                .flex_none()
                .mx(px(ui::GAP))
                .mt(px(ui::GAP))
                .px(px(10.))
                .py(px(6.))
                .flex()
                .items_center()
                .gap(px(10.))
                .rounded(px(ui::RADIUS_MD))
                .bg(UiColors::tint(ui.accent, 0.12))
                .border_1()
                .border_color(UiColors::tint(ui.accent, 0.35))
                .child(icon(glyph, ui.accent_text).size(px(15.)))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .child(
                            div()
                                .truncate()
                                .font_weight(gpui::FontWeight::MEDIUM)
                                .child(headline),
                        )
                        .child(
                            div()
                                .text_size(px(theme::TEXT_SM))
                                .text_color(ui.text_muted)
                                .child(if changed {
                                    tr("Accept applies your version of the right side")
                                } else {
                                    tr("Edit the right side or reject changes with the arrows")
                                }),
                        ),
                )
                .child(
                    ui::text_button("proposal-reject", tr("Reject"), true, ui).on_click(
                        cx.listener(|this, _: &ClickEvent, _, cx| this.reject_proposal(cx)),
                    ),
                )
                .child(
                    ui::primary_button("proposal-accept", tr("Accept"), true, ui)
                        .when_some(accept_keys, |button, keys| {
                            button.tooltip(ui::tooltip(tr("Accept"), Some(keys)))
                        })
                        .on_click(
                            cx.listener(|this, _: &ClickEvent, _, cx| this.accept_proposal(cx)),
                        ),
                ),
        )
    }

    fn render_toolbar(&self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let ui = Theme::ui(cx);
        let keys =
            |action: &dyn gpui::Action| ui::shortcut_in(action, &self.focus_handle, window, cx);
        let count = self
            .model
            .as_ref()
            .filter(|_| self.comparable())
            .map(|model| model.hunks.len());
        let counter = match count {
            Some(0) => tr("No differences").to_string(),
            Some(count) => trf("Differences: {0}", &[&count]),
            None => String::new(),
        };
        let git = self.git.read(cx);
        let path = git
            .repo_for(&self.key)
            .and_then(|repo| repo.repo.relative(&self.key))
            .unwrap_or_else(|| self.title().to_string());
        let comparable = self.comparable();
        let unified = self.unified;
        div()
            .flex_none()
            .h(px(TOOLBAR_HEIGHT))
            .px_2()
            .flex()
            .items_center()
            .gap_1()
            .child(
                ui::icon_button("diff-previous", IconName::ArrowUp, ui)
                    .tooltip(ui::tooltip(
                        tr("Previous Difference"),
                        keys(&PreviousDifference),
                    ))
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                        this.go_to_difference(false, window, cx)
                    })),
            )
            .child(
                ui::icon_button("diff-next", IconName::ArrowDown, ui)
                    .tooltip(ui::tooltip(tr("Next Difference"), keys(&NextDifference)))
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                        this.go_to_difference(true, window, cx)
                    })),
            )
            .child(
                div()
                    .ml_2()
                    .flex_none()
                    .text_size(px(theme::TEXT_SM))
                    .text_color(ui.text_muted)
                    .child(counter),
            )
            .child(div().flex_1())
            .child(
                div()
                    .min_w_0()
                    .mr_2()
                    .truncate()
                    .text_size(px(theme::TEXT_SM))
                    .text_color(ui.dim)
                    .child(path),
            )
            .when(comparable, |bar| {
                bar.child(
                    ui::toggle_button("diff-side-by-side", IconName::SplitRight, !unified, ui)
                        .tooltip(ui::tooltip(tr("Side by Side"), None))
                        .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                            this.set_unified(false, window, cx)
                        })),
                )
                .child(
                    ui::toggle_button("diff-unified", IconName::Unified, unified, ui)
                        .tooltip(ui::tooltip(tr("Unified"), None))
                        .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                            this.set_unified(true, window, cx)
                        })),
                )
            })
            .when(self.can_jump(), |bar| {
                bar.child(
                    ui::icon_button("diff-jump", IconName::Pencil, ui)
                        .tooltip(ui::tooltip(tr("Jump to Source"), keys(&JumpToSource)))
                        .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                            this.jump_to_source(window, cx)
                        })),
                )
            })
    }

    /// The captions over the sides: "HEAD · 4d7de13" and "Working copy" — or a comparison's labels.
    fn render_captions(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let ui = Theme::ui(cx);
        let (head, working) = match &self.compare {
            Some(compare) => (
                Self::side_caption(&compare.left),
                Self::side_caption(&compare.right),
            ),
            None if self.proposal.is_some() => (
                tr("Current version").to_string(),
                match self.proposal.as_ref().map(|proposal| &proposal.owner) {
                    Some(ProposalOwner::Plugin(plugin)) => trf("Proposed by {0}", &[&plugin.name]),
                    Some(ProposalOwner::Claude { agent, .. }) => trf("Proposed by {0}", &[agent]),
                    None => String::new(),
                },
            ),
            None => {
                let head = self
                    .git
                    .read(cx)
                    .repo_for(&self.key)
                    .and_then(|repo| repo.status.branch.oid.clone())
                    .map(|oid| trf("HEAD · {0}", &[&oid.chars().take(7).collect::<String>()]))
                    .unwrap_or_else(|| tr("HEAD").to_string());
                let working = match &self.working {
                    Some(_) => tr("Working copy"),
                    None => tr("Deleted"),
                };
                (head, working.to_string())
            }
        };
        let caption = |text: String| {
            div()
                .flex_1()
                .min_w_0()
                .px_3()
                .truncate()
                .text_size(px(theme::TEXT_SM))
                .text_color(ui.dim)
                .child(text)
        };
        let row = div()
            .flex_none()
            .h(px(CAPTION_HEIGHT))
            .flex()
            .items_center();
        if self.unified {
            row.child(caption(format!("{head} → {working}")))
        } else {
            row.child(caption(head))
                .child(div().flex_none().w(px(DIVIDER_WIDTH)))
                .child(caption(working))
        }
    }

    fn render_side_by_side(&self, cx: &Context<Self>) -> AnyElement {
        let ui = Theme::ui(cx);
        let left = match &self.base_editor {
            Some(editor) => editor.clone().into_any_element(),
            None if self.new_file => {
                let text = match &self.compare {
                    Some(compare) => missing_note(&compare.left),
                    None => tr("The file is new").to_string(),
                };
                note(IconName::Info, &text, ui).into_any_element()
            }
            None => div().into_any_element(),
        };
        let right = match &self.working {
            Some(editor) => editor.clone().into_any_element(),
            None => {
                let text = match &self.compare {
                    Some(compare) => missing_note(&compare.right),
                    None => tr("The file is deleted").to_string(),
                };
                note(IconName::Info, &text, ui).into_any_element()
            }
        };
        let pane = |side: Side| {
            div()
                .flex_1()
                .min_w_0()
                .h_full()
                .on_scroll_wheel(cx.listener(move |this, _: &ScrollWheelEvent, _, _| {
                    this.driver = side;
                }))
        };
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_row()
            .child(pane(Side::Left).child(left))
            .child(self.render_divider(cx))
            .child(pane(Side::Right).child(right))
            .into_any_element()
    }

    /// The strip between the sides: a band from each block on the left to its block on the right,
    /// and on it the block's revert arrow and commit checkbox.
    fn render_divider(&self, cx: &Context<Self>) -> AnyElement {
        let ui = Theme::ui(cx);
        let strip = div()
            .relative()
            .flex_none()
            .w(px(DIVIDER_WIDTH))
            .h_full()
            .overflow_hidden();
        let (Some(model), Some(left), Some(right)) = (
            self.model.clone(),
            self.base_editor.clone(),
            self.working.clone(),
        ) else {
            return strip
                .child(
                    div()
                        .absolute()
                        .top_0()
                        .bottom_0()
                        .left(px(DIVIDER_WIDTH / 2.))
                        .w(px(1.))
                        .bg(ui.divider),
                )
                .into_any_element();
        };
        // A block just reverted: its band fades out where the block is now (the decorations ask
        // for the frames).
        let replaced = self.reverted_index(&model);
        let fading = self.reverted.as_ref().map(|reverted| {
            let band = Hunk {
                old: reverted.old.clone(),
                new: reverted.new.clone(),
            };
            let t = motion::progress(reverted.since, motion::FADE);
            (band, faded(block_colors(reverted.kind, &ui).0, t))
        });
        let bands = canvas(|_, _, _| (), {
            let model = model.clone();
            let (left, right) = (left.clone(), right.clone());
            move |bounds, (), window, cx| {
                // The final offsets of this frame: both editors are laid out by now.
                let ly = left.read(cx).scroll.y;
                let ry = right.read(cx).scroll.y;
                let blocks = model
                    .hunks
                    .iter()
                    .enumerate()
                    .filter(|(index, _)| replaced != Some(*index))
                    .map(|(_, hunk)| (hunk, block_colors(hunk.kind(), &ui).0))
                    .chain(fading.as_ref().map(|(hunk, color)| (hunk, *color)));
                for (hunk, color) in blocks {
                    let geometry = BandGeometry::new(hunk, ly, ry);
                    if !geometry.visible(f32::from(bounds.size.height)) {
                        continue;
                    }
                    paint_band(bounds, &geometry, color, window);
                }
            }
        })
        .absolute()
        .size_full();
        let ly = left.read(cx).scroll.y;
        let ry = right.read(cx).scroll.y;
        let checkboxes = self.has_checkboxes(cx);
        let arrows = self.can_revert();
        let git = self.git.read(cx);
        let mut buttons = Vec::new();
        for (index, hunk) in model.hunks.iter().enumerate() {
            if replaced == Some(index) {
                continue;
            }
            let geometry = BandGeometry::new(hunk, ly, ry);
            // The buttons are laid out before the editors settle: a frame late while scrolling.
            if geometry.left_top.max(geometry.right_top) < -100.
                || geometry.left_top.min(geometry.right_top) > 4000.
            {
                continue;
            }
            let arrow_top = geometry.button_top(true);
            if arrows {
                buttons.push(
                    div()
                        .id(("diff-revert", index))
                        .absolute()
                        .top(px(arrow_top))
                        .left(px(2.))
                        .size(px(DIVIDER_BUTTON))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(px(ui::RADIUS_XS))
                        .cursor_pointer()
                        .hover(move |style| style.bg(ui.hover))
                        .tooltip(ui::tooltip(
                            if self.proposal.is_some() {
                                tr("Reject This Change")
                            } else {
                                tr("Revert")
                            },
                            None,
                        ))
                        .on_click(
                            cx.listener(move |this, _: &ClickEvent, _, cx| this.revert(index, cx)),
                        )
                        .child(icon(IconName::ArrowRight, ui.text_muted).size(px(11.)))
                        .into_any_element(),
                );
            }
            if checkboxes {
                let included = git.is_hunk_included(&self.key, hunk);
                buttons.push(
                    div()
                        .id(("diff-include", index))
                        .absolute()
                        .top(px(geometry.button_top(false)))
                        .right(px(3.))
                        .size(px(DIVIDER_BUTTON))
                        .flex()
                        .items_center()
                        .justify_center()
                        .cursor_pointer()
                        .tooltip(ui::tooltip(tr("Include in Commit"), None))
                        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                            this.toggle_hunk(index, cx)
                        }))
                        .child(ui::checkbox(
                            ("hunk-check", index),
                            ui::CheckState::from_bool(included),
                            ui,
                        ))
                        .into_any_element(),
                );
            }
        }
        strip.child(bands).children(buttons).into_any_element()
    }

    fn render_unified(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        self.ensure_unified(window, cx);
        self.decorate_unified(cx);
        let (Some(editor), Some((_, unified))) =
            (self.unified_editor.clone(), self.unified_text.clone())
        else {
            return div().flex_1().into_any_element();
        };
        let ui = Theme::ui(cx);
        let digits = unified
            .lines
            .iter()
            .map(|line| match line {
                UnifiedLine::Context { old, new } => (*old).max(*new),
                UnifiedLine::Removed { old, .. } => *old,
                UnifiedLine::Added { new, .. } => *new,
            })
            .max()
            .map_or(1, |max| (max + 1).to_string().len())
            .max(2);
        let gutter = unified_gutter(editor.clone(), unified.clone(), digits, ui);
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_row()
            .child(gutter)
            .child(div().flex_1().min_w_0().h_full().child(editor))
            .into_any_element()
    }
}

impl Focusable for DiffView {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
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
        let right_unreadable = self
            .compare
            .as_ref()
            .is_some_and(|compare| compare.right_state == RightState::Unreadable);
        let note_text = match (&self.base, self.binary) {
            (_, true) => Some(tr("Binary files differ")),
            (Base::Unreadable, _) => {
                Some(tr("Contents can't be compared: a binary or too large file"))
            }
            _ if right_unreadable => {
                Some(tr("Contents can't be compared: a binary or too large file"))
            }
            (Base::NoRepository, _) => Some(tr("Not in a Git repository")),
            (Base::Loading | Base::Text(_), false) => None,
        };
        // The fades that have ended are dropped: no frames once nothing moves.
        if self
            .reverted
            .as_ref()
            .is_some_and(|reverted| !motion::running(reverted.since, motion::FADE))
        {
            self.reverted = None;
        }
        let body = match note_text {
            Some(text) => note(IconName::Info, text, ui).into_any_element(),
            None if matches!(self.base, Base::Loading) || self.right_loading() => {
                div().flex_1().into_any_element()
            }
            None if self.unified => self.render_unified(window, cx),
            None => {
                self.sync_scroll(cx);
                self.decorate_sides(window, cx);
                self.render_side_by_side(cx)
            }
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
        let comparable = self.comparable();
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
                cx.listener(|this, _: &RevertChange, window, cx| this.revert_at_cursor(window, cx)),
            )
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
                .capture_action(cx.listener(|_, _: &editor::Save, _, cx| cx.stop_propagation()))
            })
            .children(self.render_proposal_banner(window, cx))
            .child(self.render_toolbar(window, cx))
            .child(ui::divider(ui).mx(px(ui::GAP)))
            .when(comparable, |view| view.child(self.render_captions(cx)))
            .child(body)
    }
}
