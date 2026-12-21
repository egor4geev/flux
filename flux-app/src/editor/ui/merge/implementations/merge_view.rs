use std::ops::Range;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use flux_core::Document;
use flux_git::{ConflictKind, ConflictVersions};
use gpui::prelude::*;
use gpui::{
    AnyElement, App, ClickEvent, Context, Entity, EventEmitter, FocusHandle, Focusable, Hsla,
    Render, ScrollWheelEvent, SharedString, Task, Window, canvas, div, point, px,
};

use crate::base::dialog::Dialog;
use crate::base::icons::{IconName, icon};
use crate::base::theme::{self, Theme};
use crate::base::{components as ui, motion};
use crate::editor::api::Location;
use crate::editor::api::MergeViewEvent;
use crate::editor::diff_view::Decorations;
use crate::editor::ui::merge::{
    AcceptLeftChange, AcceptRightChange, ApplyResult, Band, Block, GitEvent, GitStore,
    JumpToSource, MergeModel, MergeView, NextConflict, Pane, Panes, PreviousConflict,
    ResolveConflicts, ResolveSimpleConflicts, Side, State, Take, WORD_DIFF_MAX_LINES, band_color,
    block_colors, button_top, canonical, captions, char_of_line, cursor_line, file_text, follow,
    glide_color, line_count, line_spans, max_scroll, one_sided, paint_band, set_scroll,
    side_pending, simple_merge, strip_button, wake_after_hold, word_ranges,
};
use crate::editor::{self, Editor, EditorEvent};
use crate::git::conflicts_dialog;
use crate::i18n::{tr, trf, trn};

/// The toolbar above the panes, the captions under it, the footer with the buttons.
const TOOLBAR_HEIGHT: f32 = 36.;

const CAPTION_HEIGHT: f32 = 24.;

const FOOTER_HEIGHT: f32 = 48.;

/// The strips between the panes: the bands, and on each conflict an arrow and a cross.
const STRIP_WIDTH: f32 = 44.;

pub(in crate::editor::ui::merge) const STRIP_BUTTON: f32 = 16.;

/// In a window narrower than this, the footer shows no key hints.
const HINTS_MIN_WINDOW: f32 = 1180.;

impl EventEmitter<MergeViewEvent> for MergeView {}

impl MergeView {
    /// The merge tool for a conflicted file (`path` absolute) of repository `repo`.
    pub fn new(
        repo: usize,
        path: PathBuf,
        git: Entity<GitStore>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let key = canonical(&path);
        let relative = git
            .read(cx)
            .repos()
            .get(repo)
            .and_then(|entry| entry.repo.relative(&key));
        let subscriptions = vec![cx.observe_in(&git, window, |this, _, window, cx| {
            this.git_changed(window, cx)
        })];
        let mut view = Self {
            repo,
            path,
            key,
            relative,
            git,
            state: State::Loading,
            modified: false,
            was_conflicted: false,
            finishing: false,
            focus_handle: cx.focus_handle(),
            _subscriptions: subscriptions,
        };
        view.load(window, cx);
        view
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The tab's label: the file name.
    pub fn title(&self) -> SharedString {
        self.path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default()
            .into()
    }

    /// The result has changes that aren't applied: closing the tab asks.
    pub fn is_modified(&self, _cx: &App) -> bool {
        self.modified
    }

    /// Closing the tab: an unapplied result is asked about; `true` — close.
    pub fn confirm_close(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Task<bool> {
        if !self.modified {
            return Task::ready(true);
        }
        let answer = Dialog::warning(tr("Discard the merge result?"))
            .message(tr(
                "What you did in the merge tool is lost; the file stays conflicted.",
            ))
            .danger(tr("Discard"))
            .cancel(tr("Cancel"))
            .show(window, cx);
        cx.spawn(async move |_, _| answer.await == Some(0))
    }

    /// The conflict kind of the file, from the status; `None` — it isn't conflicted.
    fn conflict(&self, cx: &App) -> Option<Option<ConflictKind>> {
        self.git
            .read(cx)
            .conflicts()
            .into_iter()
            .find(|change| change.path == self.key)
            .map(|change| change.conflict)
    }

    /// Reads the three versions in the background.
    fn load(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(relative) = self.relative.clone() else {
            self.state = State::Note(tr("The file is not in a Git repository").into());
            return;
        };
        let Some(kind) = self.conflict(cx) else {
            self.state = State::Note(tr("The file has no conflicts").into());
            return;
        };
        self.was_conflicted = true;
        if let Some(reason) = kind.and_then(one_sided) {
            self.state = State::OneSided(tr(reason).into());
            return;
        }
        let read = self.git.update(cx, |git, cx| {
            git.conflict_versions(self.repo, &relative, cx)
        });
        cx.spawn_in(window, async move |this, cx| {
            let versions = read.await;
            this.update_in(cx, |this, window, cx| this.loaded(versions, window, cx))
                .ok();
        })
        .detach();
    }

    fn loaded(
        &mut self,
        versions: Result<ConflictVersions, flux_git::GitError>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let versions = match versions {
            Ok(versions) => versions,
            Err(err) => {
                self.state =
                    State::Note(trf("Can't read the file's versions: {0}", &[&err]).into());
                return cx.notify();
            }
        };
        let (Some(ours), Some(theirs)) = (&versions.ours, &versions.theirs) else {
            self.state = State::OneSided(tr("One side has no such file").into());
            return cx.notify();
        };
        let base = versions.base.as_deref().unwrap_or_default();
        if [base, ours.as_slice(), theirs.as_slice()]
            .into_iter()
            .any(flux_git::is_binary)
        {
            self.state = State::OneSided(tr("A binary file: take one side whole").into());
            return cx.notify();
        }
        let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).replace("\r\n", "\n");
        let crlf = String::from_utf8_lossy(ours).contains("\r\n");
        let (base, ours, theirs) = (text(base), text(ours), text(theirs));
        let model = MergeModel::new(&base, &ours, &theirs);
        let words = model
            .blocks
            .iter()
            .map(|block| {
                let small = block.chunk.ours.len() <= WORD_DIFF_MAX_LINES
                    && block.chunk.theirs.len() <= WORD_DIFF_MAX_LINES;
                if !block.is_conflict() || !small {
                    return (Vec::new(), Vec::new());
                }
                let left = model.side_text(block, Side::Left);
                let right = model.side_text(block, Side::Right);
                let (removed, added) = flux_git::diff_words(left, right);
                (line_spans(left, &removed), line_spans(right, &added))
            })
            .collect();
        let path = self.path.clone();
        let side = |text: &str, window: &mut Window, cx: &mut Context<Self>| {
            cx.new(|cx| {
                let mut editor = Editor::new(Document::from_text(text), window, cx);
                editor.set_highlight_path(&path, cx);
                editor.read_only = true;
                editor
            })
        };
        let left = side(&ours, window, cx);
        let right = side(&theirs, window, cx);
        let result = cx.new(|cx| {
            let mut editor = Editor::new(Document::from_text(&model.initial), window, cx);
            editor.set_highlight_path(&path, cx);
            editor.recorded_changes = Some(Vec::new());
            editor
        });
        self._subscriptions
            .push(cx.subscribe(&result, |this, _, event: &EditorEvent, cx| {
                if *event == EditorEvent::Edited {
                    this.result_edited(cx);
                }
            }));
        let (ours_name, theirs_name) = self.git.read(cx).conflict_sides(self.repo);
        let state = self.git.read(cx).operation(self.repo).state;
        let captions = captions(state, &ours_name, &theirs_name);
        let focus = result.focus_handle(cx);
        self.state = State::Ready(Box::new(Panes {
            model,
            left,
            result,
            right,
            words,
            crlf,
            driver: Pane::Result,
            synced: None,
            captions,
            flashes: Vec::new(),
        }));
        // The first conflict is where the work is.
        self.go_to_conflict(true, window, cx);
        if self.focus_handle.contains_focused(window, cx) {
            window.focus(&focus);
        }
        cx.notify();
    }

    /// The git status changed: a file that stopped being conflicted closes the tab; one that
    /// became conflicted (the tab opened before the status knew) loads.
    fn git_changed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.finishing {
            return;
        }
        let conflicted = self.conflict(cx).is_some();
        if self.was_conflicted && !conflicted {
            self.modified = false;
            return cx.emit(MergeViewEvent::Close);
        }
        if !self.was_conflicted && conflicted && matches!(self.state, State::Note(_)) {
            self.load(window, cx);
        }
        cx.notify();
    }

    /// The user edited the result: the blocks follow.
    fn result_edited(&mut self, cx: &mut Context<Self>) {
        let State::Ready(panes) = &mut self.state else {
            return;
        };
        let (changes, text) = panes.result.update(cx, |editor, _| {
            let changes = editor
                .recorded_changes
                .as_mut()
                .map(std::mem::take)
                .unwrap_or_default();
            (changes, editor.document.text().clone())
        });
        if !changes.is_empty() {
            panes.model.follow_edits(&changes, &text);
            // Typing, undo: the lines a decision brought may be anywhere now.
            panes.flashes.clear();
        }
        self.update_modified(cx);
        cx.notify();
    }

    fn update_modified(&mut self, cx: &App) {
        let State::Ready(panes) = &self.state else {
            return;
        };
        let text = panes.result.read(cx).document.text();
        let decided = panes.model.blocks.iter().any(|block| {
            block.is_conflict() && (block.left != Take::Pending || block.right != Take::Pending)
        });
        self.modified = decided || *text != panes.model.initial.as_str();
    }

    // --- Taking sides ---

    /// Takes a side of a block into the result (one undoable edit).
    fn take(&mut self, index: usize, side: Side, cx: &mut Context<Self>) {
        let State::Ready(panes) = &mut self.state else {
            return;
        };
        let text = panes.result.read(cx).document.text().clone();
        let Some((range, insert, lines)) = panes.model.take_edit(index, side, &text) else {
            return;
        };
        let was = panes.model.blocks[index].clone();
        // The side's lines end the block: the whole of it, or after the side taken first.
        let brought = line_count(panes.model.side_text(&was, side));
        let new_lines = lines.end.saturating_sub(brought).max(lines.start)..lines.end;
        let (changes, text) = panes.result.update(cx, |editor, cx| {
            editor.replace_ranges(vec![(range, insert)], cx);
            let changes = editor
                .recorded_changes
                .as_mut()
                .map(std::mem::take)
                .unwrap_or_default();
            (changes, editor.document.text().clone())
        });
        // The other blocks move with the edit; this one is exactly the taken text.
        panes.model.follow(&changes, &text);
        panes.model.applied(index, side, lines.clone());
        if panes.flash(index, was, new_lines) {
            wake_after_hold(cx);
        }
        // The cursor stays on the block (the edit left it after the new text): the other side's
        // key works on the same conflict.
        let line = lines.start as usize;
        panes.result.update(cx, |editor, cx| {
            let position = editor.position(line, 0);
            editor.select_range(position..position, cx);
        });
        self.update_modified(cx);
        cx.notify();
    }

    fn ignore(&mut self, index: usize, side: Side, cx: &mut Context<Self>) {
        if let State::Ready(panes) = &mut self.state
            && let Some(was) = panes.model.blocks.get(index).cloned()
        {
            panes.model.ignore(index, side);
            if panes.model.blocks[index] != was {
                panes.flash(index, was, 0..0);
            }
        }
        self.update_modified(cx);
        cx.notify();
    }

    /// ⌃⌘→ / ⌃⌘←: the conflict at the cursor of the focused pane is resolved with one side.
    fn take_at_cursor(&mut self, side: Side, window: &mut Window, cx: &mut Context<Self>) {
        let Some((pane, line)) = self.cursor(window, cx) else {
            return;
        };
        let State::Ready(panes) = &self.state else {
            return;
        };
        let index = panes.model.block_at(pane, line).filter(|index| {
            let block = &panes.model.blocks[*index];
            block.is_conflict() && block.take(side) == Take::Pending
        });
        let Some(index) = index else {
            return;
        };
        self.take(index, side, cx);
        // From the keyboard, a side resolves the conflict (JetBrains' "Resolve using Left / Right"):
        // the other side is left out. Both sides go in with the strips' arrows.
        self.ignore(index, side.other(), cx);
        // A conflict decided from the keyboard: on to the next one, as F7 would.
        let next = match &self.state {
            State::Ready(panes) => {
                !panes.model.blocks[index].pending() && panes.model.unresolved() > 0
            }
            _ => false,
        };
        if next {
            self.go_to_conflict(true, window, cx);
        }
    }

    /// The focused pane and the line of its cursor (the result when none is focused).
    fn cursor(&self, window: &Window, cx: &App) -> Option<(Pane, u32)> {
        let State::Ready(panes) = &self.state else {
            return None;
        };
        let pane = if panes.left.focus_handle(cx).is_focused(window) {
            Pane::Left
        } else if panes.right.focus_handle(cx).is_focused(window) {
            Pane::Right
        } else {
            Pane::Result
        };
        let editor = match pane {
            Pane::Left => &panes.left,
            Pane::Result => &panes.result,
            Pane::Right => &panes.right,
        };
        Some((pane, cursor_line(editor, cx) as u32))
    }

    /// The magic wand: every pending conflict whose sides changed different words is merged.
    fn resolve_simple(&mut self, cx: &mut Context<Self>) {
        let State::Ready(panes) = &mut self.state else {
            return;
        };
        let mut merged = 0;
        let mut flashed = false;
        for index in 0..panes.model.blocks.len() {
            let block = &panes.model.blocks[index];
            if !block.is_conflict() || block.left != Take::Pending || block.right != Take::Pending {
                continue;
            }
            let Some(text) = simple_merge(
                panes.model.base_text(block),
                panes.model.side_text(block, Side::Left),
                panes.model.side_text(block, Side::Right),
            ) else {
                continue;
            };
            let rope = panes.result.read(cx).document.text().clone();
            let start = char_of_line(&rope, block.result.start);
            let end = char_of_line(&rope, block.result.end);
            let lines = block.result.start..block.result.start + line_count(&text);
            let was = block.clone();
            let (changes, rope) = panes.result.update(cx, |editor, cx| {
                editor.replace_ranges(vec![(start..end, text.clone())], cx);
                let changes = editor
                    .recorded_changes
                    .as_mut()
                    .map(std::mem::take)
                    .unwrap_or_default();
                (changes, editor.document.text().clone())
            });
            panes.model.follow(&changes, &rope);
            panes.model.merged(index, text, lines.clone());
            flashed |= panes.flash(index, was, lines);
            merged += 1;
        }
        if flashed {
            wake_after_hold(cx);
        }
        let message = if merged == 0 {
            tr("No simple conflicts: each one needs a decision").to_string()
        } else {
            trn(merged, "{n} conflict resolved", "{n} conflicts resolved")
        };
        self.git.update(cx, |git, cx| {
            git.report(GitEvent::Message(message.into()), cx)
        });
        self.update_modified(cx);
        cx.notify();
    }

    /// Whether the magic wand has something to do.
    fn has_simple(&self) -> bool {
        let State::Ready(panes) = &self.state else {
            return false;
        };
        panes.model.blocks.iter().any(|block| {
            block.is_conflict()
                && block.left == Take::Pending
                && block.right == Take::Pending
                && simple_merge(
                    panes.model.base_text(block),
                    panes.model.side_text(block, Side::Left),
                    panes.model.side_text(block, Side::Right),
                )
                .is_some()
        })
    }

    // --- Navigation ---

    /// F7 / ⇧F7: the next / previous unresolved conflict after (before) the cursor of the result;
    /// with no unresolved ones, any block.
    fn go_to_conflict(&mut self, forward: bool, window: &mut Window, cx: &mut Context<Self>) {
        let State::Ready(panes) = &mut self.state else {
            return;
        };
        let line = cursor_line(&panes.result, cx) as u32;
        let any_pending = panes.model.unresolved() > 0;
        let candidates: Vec<&Block> = panes
            .model
            .blocks
            .iter()
            .filter(|block| !any_pending || block.pending())
            .collect();
        let target = if forward {
            candidates
                .iter()
                .find(|block| block.result.start > line)
                .or(candidates.first())
        } else {
            candidates
                .iter()
                .rev()
                .find(|block| block.result.start < line)
                .or(candidates.last())
        };
        let Some(block) = target else {
            return;
        };
        let target = block.result.start as usize;
        panes.driver = Pane::Result;
        let result = panes.result.clone();
        result.update(cx, |editor, cx| {
            let position = editor.position(target, 0);
            editor.select_range(position..position, cx);
        });
        let _ = window;
        cx.notify();
    }

    /// F4: the file in its own tab, at the cursor's line of the result.
    fn jump_to_source(&mut self, cx: &mut Context<Self>) {
        let line = match &self.state {
            State::Ready(panes) => cursor_line(&panes.result, cx),
            _ => 0,
        };
        cx.emit(MergeViewEvent::OpenFile(Location {
            path: self.path.clone(),
            line,
            start: 0,
            end: 0,
        }));
    }

    // --- Finishing ---

    /// Apply: with conflicts left, asks first; then the result is written and the file marked
    /// resolved.
    fn apply(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let State::Ready(panes) = &self.state else {
            return;
        };
        let unresolved = panes.model.unresolved();
        if unresolved == 0 {
            return self.write(window, cx);
        }
        let answer = Dialog::warning(trn(
            unresolved,
            "{n} conflict is unresolved",
            "{n} conflicts are unresolved",
        ))
        .message(tr("Save the result and mark the file resolved anyway?"))
        .normal(tr("Apply"))
        .cancel(tr("Continue Merging"))
        .show(window, cx);
        cx.spawn_in(window, async move |this, cx| {
            if answer.await == Some(0) {
                this.update_in(cx, |this, window, cx| this.write(window, cx))
                    .ok();
            }
        })
        .detach();
    }

    /// Writes the result (with the file's line endings) and marks the file resolved.
    fn write(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (State::Ready(panes), Some(relative)) = (&self.state, self.relative.clone()) else {
            return;
        };
        let text = file_text(
            &panes.result.read(cx).document.text().to_string(),
            panes.crlf,
        );
        self.finish(
            relative.clone(),
            move |git, repo, cx| git.mark_resolved(repo, &relative, Some(text.into_bytes()), cx),
            window,
            cx,
        );
    }

    /// Accept Left / Accept Right: the whole file from one side.
    fn accept(&mut self, side: Side, window: &mut Window, cx: &mut Context<Self>) {
        let Some(relative) = self.relative.clone() else {
            return;
        };
        self.finish(
            relative.clone(),
            move |git, repo, cx| git.accept_side(repo, vec![relative], side.conflict_side(), cx),
            window,
            cx,
        );
    }

    /// Runs what resolves the file; on success the tab closes and, when it was the repository's
    /// last conflict, a notification says what concludes the operation.
    fn finish(
        &mut self,
        relative: String,
        resolve: impl FnOnce(
            &mut GitStore,
            usize,
            &mut Context<GitStore>,
        ) -> Task<Result<(), flux_git::GitError>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.finishing {
            return;
        }
        let repo = self.repo;
        let last = conflicts_dialog::remaining_after(&self.git, repo, &[relative], cx) == 0;
        self.finishing = true;
        let task = self.git.update(cx, |git, cx| resolve(git, repo, cx));
        let git = self.git.clone();
        cx.spawn_in(window, async move |this, cx| {
            let result = task.await;
            this.update_in(cx, |this, window, cx| {
                this.finishing = false;
                match result {
                    Ok(()) => {
                        this.modified = false;
                        let back = conflicts_dialog::opened_from_dialog(&this.key, cx);
                        if last {
                            conflicts_dialog::notify_resolved(&git, repo, cx);
                        } else if back {
                            // Opened from the Conflicts dialog: back to it, for the next file.
                            window.dispatch_action(Box::new(ResolveConflicts), cx);
                        }
                        cx.emit(MergeViewEvent::Close);
                    }
                    Err(err) => git.update(cx, |git, cx| {
                        git.notify_error(tr("Couldn't resolve the conflict"), &err, cx)
                    }),
                }
            })
            .ok();
        })
        .detach();
    }

    // --- Scrolling together ---

    /// The pane that moved alone since the last frame leads; the others follow through the blocks.
    /// Horizontally all three scroll the same.
    fn sync_scroll(&mut self, cx: &mut Context<Self>) {
        let State::Ready(panes) = &mut self.state else {
            return;
        };
        let editors = [
            panes.left.clone(),
            panes.result.clone(),
            panes.right.clone(),
        ];
        // This frame's step of a jump gliding in a pane (F7, go to line), taken before the offsets
        // are read: the others keep up with the step on screen, not the last frame's (the editor's
        // own render takes it again, only on to "now"). The pane that glides moves alone and leads.
        for editor in &editors {
            editor.update(cx, |editor, _| editor.advance_glide());
        }
        let scrolls = editors.clone().map(|editor| editor.read(cx).scroll);
        let moved = match panes.synced {
            Some(last) => [0, 1, 2].map(|i| scrolls[i].y != last[i].y),
            // The first frame: the sides come to where the result is.
            None => [false, true, false],
        };
        let alone = |i: usize| moved[i] && moved.iter().filter(|m| **m).count() == 1;
        if alone(0) {
            panes.driver = Pane::Left;
        } else if alone(1) {
            panes.driver = Pane::Result;
        } else if alone(2) {
            panes.driver = Pane::Right;
        }
        let x_moved: Vec<usize> = match panes.synced {
            Some(last) => (0..3).filter(|&i| scrolls[i].x != last[i].x).collect(),
            None => Vec::new(),
        };
        let x = (x_moved.len() == 1).then(|| scrolls[x_moved[0]].x);
        if moved.iter().any(|m| *m) {
            let max = editors.clone().map(|editor| max_scroll(&editor, cx));
            let height = |editor: &Entity<Editor>| {
                editor
                    .read(cx)
                    .layout
                    .as_ref()
                    .map_or(0., |layout| f32::from(layout.text_bounds.size.height))
            };
            let left_hunks = panes.model.hunks(Side::Left);
            let right_hunks = panes.model.hunks(Side::Right);
            // The result's offset: its own, or where the leading side takes it.
            let result_y = match panes.driver {
                Pane::Left => follow(
                    &left_hunks,
                    scrolls[0].y,
                    max[0],
                    max[1],
                    height(&editors[0]),
                    false,
                ),
                Pane::Right => follow(
                    &right_hunks,
                    scrolls[2].y,
                    max[2],
                    max[1],
                    height(&editors[2]),
                    false,
                ),
                Pane::Result => scrolls[1].y,
            };
            let result_height = height(&editors[1]);
            let left_y = match panes.driver {
                Pane::Left => scrolls[0].y,
                _ => follow(&left_hunks, result_y, max[1], max[0], result_height, true),
            };
            let right_y = match panes.driver {
                Pane::Right => scrolls[2].y,
                _ => follow(&right_hunks, result_y, max[1], max[2], result_height, true),
            };
            for (index, y) in [left_y, result_y, right_y].into_iter().enumerate() {
                let x = x.unwrap_or(scrolls[index].x);
                set_scroll(&editors[index], point(x, y), cx);
            }
        } else if let Some(x) = x {
            for (index, editor) in editors.iter().enumerate() {
                set_scroll(editor, point(x, scrolls[index].y), cx);
            }
        }
        panes.synced = Some(editors.map(|editor| editor.read(cx).scroll));
    }

    // --- Colors ---

    /// Hands the three editors their colors for this frame. A block just decided glides to its
    /// new colors, the lines it brought tinted a moment ([`Flash`]).
    ///
    /// [`Flash`]: crate::editor::ui::merge::structs::flash::Flash
    fn decorate(&self, window: &Window, cx: &mut Context<Self>) {
        let State::Ready(panes) = &self.state else {
            return;
        };
        let ui = Theme::ui(cx);
        let mut left = Decorations::default();
        let mut middle = Decorations::default();
        let mut right = Decorations::default();
        let left_text = panes.left.read(cx).document.text().clone();
        let right_text = panes.right.read(cx).document.text().clone();
        let range = |lines: &Range<u32>| lines.start as usize..lines.end as usize;
        for (index, block) in panes.model.blocks.iter().enumerate() {
            let flash = panes
                .flash_of(index)
                .map(|flash| (flash, flash.glide(window)));
            // The colors in a pane: as the block is, or on their way there from how it was.
            let colors = |side: Option<Side>| {
                let now = block_colors(block, side, &ui);
                let Some((flash, t)) = flash else {
                    return now;
                };
                let was = block_colors(&flash.was, side, &ui);
                let background = glide_color(was.map(|c| c.0), now.map(|c| c.0), t)?;
                let line = glide_color(was.map(|c| c.1), now.map(|c| c.1), t)?;
                Some((background, line))
            };
            if let Some((background, line)) = colors(None) {
                if block.result.is_empty() {
                    middle.boundaries.push((block.result.start as usize, line));
                } else {
                    middle.lines.push((range(&block.result), background));
                }
            }
            // The lines the decision brought, over the block's color.
            if let Some((flash, _)) = flash
                && !flash.lines.is_empty()
            {
                let tint = flash.tint(window);
                if tint > 0. {
                    middle
                        .lines
                        .push((range(&flash.lines), ui.diff_modified_bg.opacity(tint)));
                }
            }
            for (side, decorations, text) in [
                (Side::Left, &mut left, &left_text),
                (Side::Right, &mut right, &right_text),
            ] {
                let Some((background, line)) = colors(Some(side)) else {
                    continue;
                };
                let lines = block.lines(side);
                if lines.is_empty() {
                    decorations.boundaries.push((lines.start as usize, line));
                } else {
                    decorations.lines.push((range(lines), background));
                }
                // The changed words of a side still waiting; decided, they fade with the rest.
                let words_shown = if side_pending(block, side) {
                    1.
                } else {
                    match flash {
                        Some((flash, t)) if side_pending(&flash.was, side) => 1. - t,
                        _ => 0.,
                    }
                };
                if words_shown > 0.
                    && let Some((left_words, right_words)) = panes.words.get(index)
                {
                    let words = match side {
                        Side::Left => left_words,
                        Side::Right => right_words,
                    };
                    decorations.words.extend(word_ranges(
                        text,
                        lines.start,
                        words,
                        ui.diff_conflict_word.opacity(words_shown),
                    ));
                }
            }
        }
        for (editor, decorations) in [
            (&panes.left, left),
            (&panes.result, middle),
            (&panes.right, right),
        ] {
            editor.update(cx, |editor, _| {
                editor.frame_decorations = Some(Rc::new(decorations))
            });
        }
    }

    // --- Rendering ---

    fn render_toolbar(&self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let ui = Theme::ui(cx);
        let keys =
            |action: &dyn gpui::Action| ui::shortcut_in(action, &self.focus_handle, window, cx);
        let counter = match &self.state {
            State::Ready(panes) if panes.model.conflicts() == 0 => tr("No conflicts").to_string(),
            State::Ready(panes) => match panes.model.unresolved() {
                0 => tr("All conflicts resolved").to_string(),
                left => trn(left, "{n} conflict left", "{n} conflicts left"),
            },
            _ => String::new(),
        };
        let resolved = matches!(&self.state, State::Ready(panes) if panes.model.unresolved() == 0);
        let path = self
            .relative
            .clone()
            .unwrap_or_else(|| self.title().to_string());
        let ready = matches!(self.state, State::Ready(_));
        let wand = self.has_simple();
        div()
            .flex_none()
            .h(px(TOOLBAR_HEIGHT))
            .px_2()
            .flex()
            .items_center()
            .gap_1()
            .when(ready, |bar| {
                bar.child(
                    ui::icon_button("merge-previous", IconName::ArrowUp, ui)
                        .tooltip(ui::tooltip(
                            tr("Previous Conflict"),
                            keys(&PreviousConflict),
                        ))
                        .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                            this.go_to_conflict(false, window, cx)
                        })),
                )
                .child(
                    ui::icon_button("merge-next", IconName::ArrowDown, ui)
                        .tooltip(ui::tooltip(tr("Next Conflict"), keys(&NextConflict)))
                        .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                            this.go_to_conflict(true, window, cx)
                        })),
                )
            })
            .child(
                div()
                    .ml_2()
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap_1p5()
                    .text_size(px(theme::TEXT_SM))
                    .text_color(if resolved { ui.success } else { ui.text_muted })
                    .when(resolved, |label| {
                        label.child(icon(IconName::CheckCircle, ui.success).size(px(13.)))
                    })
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
            .when(wand, |bar| {
                bar.child(
                    ui::icon_button("merge-wand", IconName::Sparkle, ui)
                        .tooltip(ui::tooltip(tr("Resolve Simple Conflicts"), None))
                        .on_click(
                            cx.listener(|this, _: &ClickEvent, _, cx| this.resolve_simple(cx)),
                        ),
                )
            })
            .when(ready, |bar| {
                bar.child(
                    ui::icon_button("merge-jump", IconName::Pencil, ui)
                        .tooltip(ui::tooltip(tr("Jump to Source"), keys(&JumpToSource)))
                        .on_click(
                            cx.listener(|this, _: &ClickEvent, _, cx| this.jump_to_source(cx)),
                        ),
                )
            })
    }

    /// The captions over the panes: the sides and the result.
    fn render_captions(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let ui = Theme::ui(cx);
        let (left, right) = match &self.state {
            State::Ready(panes) => panes.captions.clone(),
            _ => Default::default(),
        };
        let caption = |text: String, center: bool| {
            div()
                .flex_1()
                .min_w_0()
                .px_3()
                .truncate()
                .when(center, |caption| caption.text_center())
                .text_size(px(theme::TEXT_SM))
                .text_color(ui.dim)
                .child(text)
        };
        div()
            .flex_none()
            .h(px(CAPTION_HEIGHT))
            .flex()
            .items_center()
            .child(caption(left, false))
            .child(div().flex_none().w(px(STRIP_WIDTH)))
            .child(caption(tr("Result").to_string(), true))
            .child(div().flex_none().w(px(STRIP_WIDTH)))
            .child(caption(right, false))
    }

    fn render_panes(&self, cx: &Context<Self>) -> AnyElement {
        let State::Ready(panes) = &self.state else {
            return div().flex_1().into_any_element();
        };
        let pane = |which: Pane, editor: &Entity<Editor>| {
            div()
                .flex_1()
                .min_w_0()
                .h_full()
                .on_scroll_wheel(cx.listener(move |this, _: &ScrollWheelEvent, _, _| {
                    if let State::Ready(panes) = &mut this.state {
                        panes.driver = which;
                    }
                }))
                .child(editor.clone())
        };
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_row()
            .child(pane(Pane::Left, &panes.left))
            .child(self.render_strip(Side::Left, cx))
            .child(pane(Pane::Result, &panes.result))
            .child(self.render_strip(Side::Right, cx))
            .child(pane(Pane::Right, &panes.right))
            .into_any_element()
    }

    /// A strip between a side and the result: a band from each block of the side to its lines in
    /// the result, and on each pending conflict the arrow that takes the side and the cross that
    /// ignores it.
    fn render_strip(&self, side: Side, cx: &Context<Self>) -> AnyElement {
        let ui = Theme::ui(cx);
        let strip = div()
            .relative()
            .flex_none()
            .w(px(STRIP_WIDTH))
            .h_full()
            .overflow_hidden();
        let State::Ready(panes) = &self.state else {
            return strip.into_any_element();
        };
        let side_editor = match side {
            Side::Left => panes.left.clone(),
            Side::Right => panes.right.clone(),
        };
        let result_editor = panes.result.clone();
        // Bands: (side lines, result lines, color), drawn with the offsets of this frame.
        // A block just decided: its band glides to its new color, or fades out (the decorations
        // ask for the frames).
        let bands: Vec<(Range<u32>, Range<u32>, Hsla)> = panes
            .model
            .blocks
            .iter()
            .enumerate()
            .filter_map(|(index, block)| {
                let now = band_color(block, side, &ui);
                let color = match panes.flash_of(index) {
                    Some(flash) => glide_color(
                        band_color(&flash.was, side, &ui),
                        now,
                        motion::progress(flash.since, motion::FADE),
                    ),
                    None => now,
                }?;
                Some((block.lines(side).clone(), block.result.clone(), color))
            })
            .collect();
        let bands = canvas(|_, _, _| (), {
            let (side_editor, result_editor) = (side_editor.clone(), result_editor.clone());
            move |bounds, (), window, cx| {
                let side_scroll = side_editor.read(cx).scroll.y;
                let result_scroll = result_editor.read(cx).scroll.y;
                for (lines, result, color) in &bands {
                    let (from, to) = match side {
                        Side::Left => ((lines, side_scroll), (result, result_scroll)),
                        Side::Right => ((result, result_scroll), (lines, side_scroll)),
                    };
                    let band = Band::new(from.0, from.1, to.0, to.1);
                    if band.visible(f32::from(bounds.size.height)) {
                        paint_band(bounds, &band, *color, window);
                    }
                }
            }
        })
        .absolute()
        .size_full();
        let side_scroll = side_editor.read(cx).scroll.y;
        let result_scroll = result_editor.read(cx).scroll.y;
        let mut buttons = Vec::new();
        for (index, block) in panes.model.blocks.iter().enumerate() {
            if !block.is_conflict() || block.take(side) != Take::Pending {
                continue;
            }
            let lines = block.lines(side);
            let top = button_top(lines, side_scroll);
            let _ = result_scroll;
            // Laid out before the editors settle: a frame late while scrolling.
            if !(-100. ..=4000.).contains(&top) {
                continue;
            }
            let (arrow, arrow_x, cross_x) = match side {
                Side::Left => (IconName::ArrowRight, 4., 24.),
                Side::Right => (IconName::ArrowLeft, 24., 4.),
            };
            let id = index * 2 + usize::from(side == Side::Right);
            buttons.push(
                strip_button(("merge-take", id), arrow, ui.diff_conflict, ui)
                    .top(px(top))
                    .left(px(arrow_x))
                    .tooltip(ui::tooltip(tr("Accept"), None))
                    .on_click(
                        cx.listener(move |this, _: &ClickEvent, _, cx| this.take(index, side, cx)),
                    )
                    .into_any_element(),
            );
            buttons.push(
                strip_button(("merge-ignore", id), IconName::Close, ui.text_muted, ui)
                    .top(px(top))
                    .left(px(cross_x))
                    .tooltip(ui::tooltip(tr("Ignore"), None))
                    .on_click(
                        cx.listener(move |this, _: &ClickEvent, _, cx| {
                            this.ignore(index, side, cx)
                        }),
                    )
                    .into_any_element(),
            );
        }
        strip.child(bands).children(buttons).into_any_element()
    }

    /// Instead of the panes: why there is nothing to merge, or what can be taken.
    fn render_note(&self, cx: &mut Context<Self>) -> AnyElement {
        let ui = Theme::ui(cx);
        let (text, one_sided) = match &self.state {
            State::Loading => return div().flex_1().into_any_element(),
            State::Note(text) => (text.clone(), false),
            State::OneSided(text) => (text.clone(), true),
            State::Ready(_) => return div().into_any_element(),
        };
        div()
            .flex_1()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap_3()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .text_color(ui.text_muted)
                    .child(
                        icon(
                            if one_sided {
                                IconName::Warning
                            } else {
                                IconName::Info
                            },
                            if one_sided { ui.warning } else { ui.dim },
                        )
                        .size(px(14.)),
                    )
                    .child(text),
            )
            .into_any_element()
    }

    fn render_footer(&self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let ui = Theme::ui(cx);
        let ready = matches!(self.state, State::Ready(_));
        let can_accept =
            matches!(self.state, State::Ready(_) | State::OneSided(_)) && !self.finishing;
        let apply_keys = ui::shortcut_in(&ApplyResult, &self.focus_handle, window, cx);
        let (left, right) = match &self.state {
            State::Ready(panes) => panes.captions.clone(),
            _ => Default::default(),
        };
        let accept = |id: &'static str, label: &'static str, side: Side, caption: String| {
            ui::text_button(id, label, false, ui)
                .when(!caption.is_empty(), |button| {
                    button.tooltip(ui::tooltip(caption, None))
                })
                .when(!can_accept, |button| button.opacity(0.5))
                .when(can_accept, |button| {
                    button.on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        this.accept(side, window, cx)
                    }))
                })
        };
        div()
            .flex_none()
            .h(px(FOOTER_HEIGHT))
            .px_3()
            .flex()
            .items_center()
            .gap_2()
            .child(accept(
                "merge-accept-left",
                tr("Accept Left"),
                Side::Left,
                left,
            ))
            .child(accept(
                "merge-accept-right",
                tr("Accept Right"),
                Side::Right,
                right,
            ))
            .child(div().flex_1())
            // The hints go first when the window is narrow: the buttons stay.
            .when(
                ready && f32::from(window.viewport_size().width) >= HINTS_MIN_WINDOW,
                |footer| {
                    footer.child(
                        ui::hint_bar(
                            &[
                                ("F7", tr("next conflict")),
                                (
                                    &crate::base::keymap::shortcut(
                                        "merge_tool::AcceptLeftChange",
                                        "cmd-ctrl-right",
                                    ),
                                    tr("accept"),
                                ),
                            ],
                            ui,
                        )
                        .gap_3()
                        .mr_2(),
                    )
                },
            )
            .child(
                ui::text_button("merge-cancel", tr("Cancel"), false, ui).on_click(cx.listener(
                    |this, _: &ClickEvent, window, cx| {
                        let confirm = this.confirm_close(window, cx);
                        cx.spawn(async move |this, cx| {
                            if confirm.await {
                                this.update(cx, |this, cx| {
                                    this.modified = false;
                                    cx.emit(MergeViewEvent::Close)
                                })
                                .ok();
                            }
                        })
                        .detach();
                    },
                )),
            )
            .child(
                ui::primary_button("merge-apply", tr("Apply"), ready && !self.finishing, ui)
                    .tooltip(ui::tooltip(tr("Apply"), apply_keys))
                    .when(ready && !self.finishing, |button| {
                        button.on_click(
                            cx.listener(|this, _: &ClickEvent, window, cx| this.apply(window, cx)),
                        )
                    }),
            )
    }
}

impl Focusable for MergeView {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        match &self.state {
            State::Ready(panes) => panes.result.focus_handle(cx),
            _ => self.focus_handle.clone(),
        }
    }
}

impl Render for MergeView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ui = Theme::ui(cx);
        let ready = matches!(self.state, State::Ready(_));
        if ready {
            self.sync_scroll(cx);
            // The flashes that have ended are dropped: no frames once nothing moves.
            if let State::Ready(panes) = &mut self.state {
                panes.flashes.retain(|flash| !flash.done());
            }
            self.decorate(window, cx);
        }
        let body = if ready {
            self.render_panes(cx)
        } else {
            self.render_note(cx)
        };
        div()
            .key_context("MergeView")
            .track_focus(&self.focus_handle)
            .size_full()
            .flex()
            .flex_col()
            // ⌘S in the result would ask where to save a document without a path: Apply writes it.
            .capture_action(cx.listener(|_, _: &editor::Save, _, cx| cx.stop_propagation()))
            .on_action(cx.listener(|this, _: &NextConflict, window, cx| {
                this.go_to_conflict(true, window, cx)
            }))
            .on_action(cx.listener(|this, _: &PreviousConflict, window, cx| {
                this.go_to_conflict(false, window, cx)
            }))
            .on_action(cx.listener(|this, _: &AcceptLeftChange, window, cx| {
                this.take_at_cursor(Side::Left, window, cx)
            }))
            .on_action(cx.listener(|this, _: &AcceptRightChange, window, cx| {
                this.take_at_cursor(Side::Right, window, cx)
            }))
            .on_action(cx.listener(|this, _: &ApplyResult, window, cx| this.apply(window, cx)))
            .on_action(cx.listener(|this, _: &JumpToSource, _, cx| this.jump_to_source(cx)))
            .on_action(
                cx.listener(|this, _: &ResolveSimpleConflicts, _, cx| this.resolve_simple(cx)),
            )
            .child(self.render_toolbar(window, cx))
            .child(ui::divider(ui).mx(px(ui::GAP)))
            .when(ready, |view| view.child(self.render_captions(cx)))
            .child(body)
            .child(ui::divider(ui).mx(px(ui::GAP)))
            .child(self.render_footer(window, cx))
    }
}
