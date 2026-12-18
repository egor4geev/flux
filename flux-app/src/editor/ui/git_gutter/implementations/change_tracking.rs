//! The changes against the base: computing them again after edits, a new base or path.

use std::sync::Arc;
use std::time::Duration;

use flux_core::text::line_start;
use flux_core::{Assoc, ChangeSet, Rope, TextChange};
use flux_git::Hunk;
use gpui::Context;

use crate::editor::Editor;

/// Typing is coalesced for this long before the blocks are computed again.
const RECOMPUTE_DELAY: Duration = Duration::from_millis(30);

/// Larger documents get no markers.
const MAX_TEXT_CHARS: usize = 4 * 1024 * 1024;

/// The HEAD version arrived (or changed: a commit, a checkout): the blocks are computed anew.
pub fn set_base(editor: &mut Editor, base: Option<Arc<str>>, cx: &mut Context<Editor>) {
    editor.git.base = base.map(|base| match base.contains('\r') {
        true => Arc::from(base.replace("\r\n", "\n")),
        false => base,
    });
    editor.git.popup = None;
    crate::editor::blame::head_moved(editor, cx);
    if editor.git.base.is_none() {
        editor.git.hunks.clear();
        editor.git.task = None;
        editor.git.fresh = true;
        editor.git.version += 1;
        return cx.notify();
    }
    schedule(editor, Duration::ZERO, cx);
}

/// The text changed: the blocks follow the edit now and are computed again a moment later.
pub fn text_changed(editor: &mut Editor, changes: &[TextChange], cx: &mut Context<Editor>) {
    editor.git.popup = None;
    if editor.git.base.is_none() {
        return;
    }
    let text = editor.document.text().clone();
    for (index, change) in changes.iter().enumerate() {
        let after = changes.get(index + 1).map_or(&text, |next| &next.old_text);
        shift_hunks(
            &mut editor.git.hunks,
            &change.old_text,
            after,
            &change.changes,
        );
    }
    schedule(editor, RECOMPUTE_DELAY, cx);
}

/// The document's path changed (Save As, a rename in the tree): its HEAD version is another file's.
pub fn path_changed(editor: &mut Editor, cx: &mut Context<Editor>) {
    let Some(store) = editor.git.store.clone() else {
        return;
    };
    let this = cx.entity();
    editor.git.base = None;
    editor.git.hunks.clear();
    editor.git.popup = None;
    editor.git.task = None;
    editor.git.version += 1;
    cx.defer(move |cx| {
        store
            .update(cx, |store, cx| store.load_base(&this, cx))
            .ok();
    });
}

/// Computes the blocks in the background after `delay`; a newer request replaces this one.
fn schedule(editor: &mut Editor, delay: Duration, cx: &mut Context<Editor>) {
    let Some(base) = editor.git.base.clone() else {
        return;
    };
    editor.git.version += 1;
    editor.git.fresh = false;
    let version = editor.git.version;
    let text = editor.document.text().clone();
    editor.git.task = Some(cx.spawn(async move |this, cx| {
        if !delay.is_zero() {
            cx.background_executor().timer(delay).await;
        }
        let hunks = cx
            .background_executor()
            .spawn(async move { compute(&base, &text) })
            .await;
        this.update(cx, |editor, cx| {
            if editor.git.version == version {
                editor.git.hunks = hunks;
                editor.git.fresh = true;
                cx.notify();
            }
        })
        .ok();
    }));
}

/// The blocks of `text` against the (normalized) base.
pub(in crate::editor::ui::git_gutter) fn compute(base: &str, text: &Rope) -> Vec<Hunk> {
    if text.len_chars() > MAX_TEXT_CHARS {
        return Vec::new();
    }
    let text = text.to_string();
    let text = match text.contains('\r') {
        true => text.replace("\r\n", "\n"),
        false => text,
    };
    flux_git::diff_lines(base, &text)
}

/// Moves the blocks' lines through an edit (`old` → `new` text): the markers stay with their lines
/// until the blocks are computed again.
pub(in crate::editor::ui::git_gutter) fn shift_hunks(
    hunks: &mut [Hunk],
    old: &Rope,
    new: &Rope,
    changes: &ChangeSet,
) {
    let map = |line: u32| -> u32 {
        let line = line as usize;
        if line >= old.len_lines() {
            return new.len_lines() as u32;
        }
        let pos = changes.map_pos(line_start(old, line), Assoc::Before);
        new.char_to_line(pos.min(new.len_chars())) as u32
    };
    for hunk in hunks.iter_mut() {
        let start = map(hunk.new.start);
        let end = if hunk.new.is_empty() {
            start
        } else {
            map(hunk.new.end).max(start)
        };
        hunk.new = start..end;
    }
}
