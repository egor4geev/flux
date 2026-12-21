//! Commands on a commit: showing it in the log, copying it, its diff.

use std::path::PathBuf;

use flux_git_store::actions as git;
use gpui::prelude::*;
use gpui::{ClipboardItem, Context, Div, Window, actions};

use crate::editor::Editor;
use crate::editor::actions::OpenCompareDiff;
use crate::editor::diff_view::DiffSide;
use crate::editor::ui::blame::toggle;
use crate::i18n::tr;

actions!(
    git,
    [
        /// Annotations off (the gutter's menu).
        CloseAnnotations,
        /// The gutter's menu over an annotation: its commit's hash to the clipboard…
        CopyAnnotationRevision,
        /// …the diff of the file in that commit…
        ShowAnnotationDiff,
        /// …the commit in the log.
        ShowAnnotationInLog,
    ]
);

// --- Commands on a commit ---

fn commit_oid(editor: &Editor, commit: usize) -> Option<(usize, String)> {
    let annotations = editor.blame.annotations.as_ref()?;
    let oid = annotations.commits.get(commit)?.oid.clone();
    Some((annotations.repo_index, oid))
}

pub(in crate::editor::ui::blame) fn show_in_log(
    editor: &mut Editor,
    commit: usize,
    window: &mut Window,
    cx: &mut Context<Editor>,
) {
    if let Some((repo, oid)) = commit_oid(editor, commit) {
        if let Some(annotations) = editor.blame.annotations.as_mut() {
            annotations.popup = None;
        }
        window.dispatch_action(Box::new(git::ShowCommitInLog { repo, oid }), cx);
    }
}

pub(in crate::editor::ui::blame) fn copy_revision(
    editor: &mut Editor,
    commit: usize,
    cx: &mut Context<Editor>,
) {
    if let Some((_, oid)) = commit_oid(editor, commit) {
        cx.write_to_clipboard(ClipboardItem::new_string(oid));
        editor.show_status(tr("Revision number copied").into(), cx);
    }
}

/// The diff of the file in a commit: its parent ↔ the commit.
pub(in crate::editor::ui::blame) fn show_diff(
    editor: &mut Editor,
    commit: usize,
    window: &mut Window,
    cx: &mut Context<Editor>,
) {
    let Some(annotations) = editor.blame.annotations.as_ref() else {
        return;
    };
    let Some(blamed) = annotations.commits.get(commit) else {
        return;
    };
    let Some(path) = editor.document.path().map(PathBuf::from) else {
        return;
    };
    let short: String = blamed.oid.chars().take(8).collect();
    let action = OpenCompareDiff {
        repo: annotations.repo_index,
        path,
        left: DiffSide::Revision {
            rev: format!("{}^", blamed.oid),
            path: blamed.path.clone(),
            label: format!("{short}^"),
        },
        right: DiffSide::Revision {
            rev: blamed.oid.clone(),
            path: blamed.path.clone(),
            label: short,
        },
    };
    window.dispatch_action(Box::new(action), cx);
}

/// The editor's annotation actions: those of the gutter's menu (they act on the commit it was
/// opened on).
pub fn actions(root: Div, editor: &Editor, cx: &mut Context<Editor>) -> Div {
    let Some(annotations) = &editor.blame.annotations else {
        return root;
    };
    let root = root.on_action(cx.listener(|editor, _: &CloseAnnotations, _, cx| {
        if editor.blame.annotations.is_some() {
            toggle(editor, cx);
        }
    }));
    if annotations.menu_commit.is_none() {
        return root;
    }
    let commit = move |editor: &Editor| editor.blame.annotations.as_ref()?.menu_commit;
    root.on_action(
        cx.listener(move |editor, _: &CopyAnnotationRevision, _, cx| {
            if let Some(commit) = commit(editor) {
                copy_revision(editor, commit, cx);
            }
        }),
    )
    .on_action(
        cx.listener(move |editor, _: &ShowAnnotationDiff, window, cx| {
            if let Some(commit) = commit(editor) {
                show_diff(editor, commit, window, cx);
            }
        }),
    )
    .on_action(
        cx.listener(move |editor, _: &ShowAnnotationInLog, window, cx| {
            if let Some(commit) = commit(editor) {
                show_in_log(editor, commit, window, cx);
            }
        }),
    )
}
