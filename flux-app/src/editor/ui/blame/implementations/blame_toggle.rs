//! Turning the annotations on and off, and keeping them in line with edits.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use flux_core::transaction::Operation;
use flux_core::{Rope, TextChange};
use gpui::{Context, SharedString};

use crate::editor::Editor;
use crate::editor::git_gutter::PopupMotion;
use crate::editor::ui::blame::Annotations;
use crate::i18n::tr;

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
        shades: Vec::new(),
        lines: Vec::new(),
        author_chars: 0,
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

/// The commit of each line after an edit (`ops` over `old`): lines that the edit touched are not
/// committed (until git says otherwise), inserted lines are new, deleted lines go.
fn shift_lines(lines: &[Option<usize>], old: &Rope, ops: &[Operation]) -> Vec<Option<usize>> {
    let mut shifted = Vec::with_capacity(lines.len() + 8);
    let at = |line: usize| lines.get(line).copied().flatten();
    let mut pos = 0;
    let mut line = 0;
    // The commit of the line being put together in the new text.
    let mut current = at(0);
    for op in ops {
        match op {
            Operation::Retain(n) => {
                let end = (pos + n).min(old.len_chars());
                let breaks = old.char_to_line(end) - old.char_to_line(pos);
                for _ in 0..breaks {
                    shifted.push(current);
                    line += 1;
                    current = at(line);
                }
                pos = end;
            }
            Operation::Delete(n) => {
                let end = (pos + n).min(old.len_chars());
                line += old.char_to_line(end) - old.char_to_line(pos);
                // Whole lines deleted (from a line start to a line start): the line after them is
                // untouched.
                let at_start = |at: usize| at == 0 || old.char(at - 1) == '\n';
                current = match at_start(pos) && at_start(end) && end < old.len_chars() {
                    true => at(line),
                    false => None,
                };
                pos = end;
            }
            Operation::Insert(text) => {
                current = None;
                for _ in text.matches('\n') {
                    shifted.push(None);
                }
            }
        }
    }
    // What the operations didn't cover is kept as it was.
    let rest = old.len_chars().saturating_sub(pos);
    if rest > 0 {
        let breaks = old.char_to_line(old.len_chars()) - old.char_to_line(pos);
        for _ in 0..breaks {
            shifted.push(current);
            line += 1;
            current = at(line);
        }
    }
    shifted.push(current);
    shifted
}

#[cfg(test)]
mod tests {
    use super::*;
    use flux_core::ChangeSet;

    fn shifted(
        lines: &[Option<usize>],
        text: &str,
        change: (usize, usize, Option<&str>),
    ) -> Vec<Option<usize>> {
        let old = Rope::from_str(text);
        let (from, to, insert) = change;
        let changes =
            ChangeSet::from_changes(old.len_chars(), [(from, to, insert.map(str::to_string))]);
        shift_lines(lines, &old, changes.ops())
    }

    #[test]
    fn labels_follow_their_lines_through_edits() {
        let lines = [Some(0), Some(1), Some(2)];
        let text = "aa\nbb\ncc";
        // A new line typed at the end of the first one: it is new, the first is touched.
        assert_eq!(
            shifted(&lines, text, (2, 2, Some("\nxx"))),
            [None, None, Some(1), Some(2)]
        );
        // The second line deleted with its break.
        assert_eq!(shifted(&lines, text, (3, 6, None)), [Some(0), Some(2)]);
        // A character typed in the last line.
        assert_eq!(
            shifted(&lines, text, (7, 7, Some("z"))),
            [Some(0), Some(1), None]
        );
        // Two lines joined.
        assert_eq!(shifted(&lines, text, (2, 3, None)), [None, Some(2)]);
    }
}
