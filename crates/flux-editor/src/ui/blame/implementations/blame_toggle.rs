//! Turning the annotations on and off, and keeping them in line with edits.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use flux_core::TextChange;
use flux_core::text::line_start;
use gpui::{Context, SharedString};

use crate::Editor;
use crate::git_gutter::PopupMotion;
use crate::model::blame::shift_lines;
use crate::ui::blame::Annotations;
use flux_base::i18n::tr;

/// The labels are read again this long after the last keystroke.
const REBLAME_DELAY: Duration = Duration::from_millis(600);

// --- Turning on and off ---

/// ⌥⌘A: annotations of the editor's file on, or off.
pub fn toggle(editor: &mut Editor, cx: &mut Context<Editor>) {
    if editor.blame.annotations.take().is_some() {
        editor.blame.column = None;
        return cx.notify();
    }
    let Some(path) = editor.document.path().map(PathBuf::from) else {
        return editor.show_status(tr("The file isn’t saved: nothing to annotate").into(), cx);
    };
    let Some(store) = editor.git.store.as_ref().and_then(|store| store.upgrade()) else {
        return editor.show_status(tr("The file isn’t in a Git repository").into(), cx);
    };
    let found = {
        let store = store.read(cx);
        store.repo_index(&path).and_then(|index| {
            let repo = store.repos()[index].repo.clone();
            let relative = repo.relative(&path)?;
            Some((index, repo, relative))
        })
    };
    let Some((repo_index, repo, relative)) = found else {
        return editor.show_status(tr("The file isn’t in a Git repository").into(), cx);
    };
    editor.blame.annotations = Some(Annotations {
        repo_index,
        repo,
        relative,
        commits: Arc::default(),
        labels: Vec::new(),
        heat: Vec::new(),
        lines: Vec::new(),
        loaded: false,
        loaded_at: None,
        version: 0,
        task: None,
        hovered: None,
        popup: None,
        popup_motion: PopupMotion::default(),
        popup_hovered: false,
        popup_task: None,
        messages: HashMap::new(),
        menu_commit: None,
    });
    editor.show_status(tr("Annotating…").into(), cx);
    request(editor, Duration::ZERO, cx);
}

/// Reads the annotations of the current text in the background after `delay`; a newer request
/// replaces this one.
fn request(editor: &mut Editor, delay: Duration, cx: &mut Context<Editor>) {
    let text = editor.document.text().clone();
    let Some(annotations) = editor.blame.annotations.as_mut() else {
        return;
    };
    annotations.version += 1;
    let version = annotations.version;
    let repo = annotations.repo.clone();
    let relative = annotations.relative.clone();
    annotations.task = Some(cx.spawn(async move |this, cx| {
        if !delay.is_zero() {
            cx.background_executor().timer(delay).await;
        }
        let result = cx
            .background_executor()
            .spawn(async move { flux_git::blame(&repo, &relative, Some(&text.to_string())) })
            .await;
        this.update(cx, |editor, cx| {
            let Some(annotations) = editor.blame.annotations.as_mut() else {
                return;
            };
            if annotations.version != version {
                return;
            }
            match result {
                Ok(blame) => {
                    let first = !annotations.loaded;
                    annotations.set(blame);
                    if first {
                        editor.show_status(SharedString::default(), cx);
                    }
                }
                // A file that isn't in HEAD (new, untracked) has nothing to annotate; a failure
                // after the annotations were shown keeps the old ones.
                Err(_) if !annotations.loaded => {
                    editor.blame.annotations = None;
                    editor.blame.column = None;
                    editor.show_status(
                        tr("No annotations: the file isn’t committed yet").into(),
                        cx,
                    );
                }
                Err(_) => {}
            }
            cx.notify();
        })
        .ok();
    }));
}

/// The document's text changed: the labels follow their lines now and are read again a moment
/// later.
pub fn text_changed(editor: &mut Editor, changes: &[TextChange], cx: &mut Context<Editor>) {
    let Some(annotations) = editor.blame.annotations.as_mut() else {
        return;
    };
    for change in changes {
        annotations.lines = shift_lines(&annotations.lines, &change.old_text, change.changes.ops());
    }
    // What follows the last line break is not a line of the file.
    let text = editor.document.text();
    if line_start(text, text.len_lines() - 1) == text.len_chars() {
        annotations.lines.truncate(text.len_lines() - 1);
    }
    annotations.popup = None;
    request(editor, REBLAME_DELAY, cx);
}

/// HEAD moved (a commit, a checkout): lines may have been committed — read again now.
pub fn head_moved(editor: &mut Editor, cx: &mut Context<Editor>) {
    if editor.blame.annotations.is_some() {
        request(editor, Duration::ZERO, cx);
    }
}

/// The document's path changed (Save As, a rename): the annotations were another file's.
pub fn path_changed(editor: &mut Editor, cx: &mut Context<Editor>) {
    if editor.blame.annotations.take().is_some() {
        editor.blame.column = None;
        cx.notify();
    }
}
