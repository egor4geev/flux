//! Parsing a document: in a budget on the UI thread, then in the background; the part in sight.

use std::future::Future;
use std::pin::Pin;
use std::time::{Duration, Instant};

use flux_syntax::{ParseJob, ParseResult};
use futures::channel::oneshot;
use gpui::{AppContext, Context};

use crate::base::theme::Theme;
use crate::editor::Editor;
use crate::editor::model::highlighter::{ParseMode, ensure_sweep};

/// Files larger than this get no highlighting: parse time and tree memory grow with the file size.
pub const MAX_HIGHLIGHT_BYTES: usize = 10 * 1024 * 1024;

/// How long a parse may take on the UI thread right after an edit.
pub const SYNC_PARSE_BUDGET: Duration = Duration::from_millis(1);

/// Starts parsing the editor's document if needed (see the module description). While a background
/// parse is running, a new one doesn't start: edits accumulate in `Syntax` and go into the next
/// parse when the current one finishes.
pub fn parse(editor: &mut Editor, mode: ParseMode, cx: &mut Context<Editor>) {
    let highlighter = &mut editor.highlighter;
    // A tab out of sight parses once it is drawn ([`in_sight`]).
    if !highlighter.wanted {
        return;
    }
    let Some(syntax) = &mut highlighter.syntax else {
        return;
    };
    let Some(job) = syntax.parse_job(editor.document.text()) else {
        return;
    };
    let job = match mode {
        ParseMode::AfterEdit => match job.run_with_budget(SYNC_PARSE_BUDGET) {
            Ok(result) => {
                syntax.finish(result);
                highlighter.ensure_map(Theme::get(cx));
                return;
            }
            Err(job) => job,
        },
        ParseMode::Background => job,
    };
    let parsing = run_in_background(job, cx);
    highlighter.parse_task = Some(cx.spawn(async move |editor, cx| {
        // A stuck WebAssembly parse never answers: the task waits until the tab closes.
        let Some(result) = parsing.await else {
            return;
        };
        editor
            .update(cx, |editor, cx| {
                let highlighter = &mut editor.highlighter;
                if let Some(syntax) = &mut highlighter.syntax {
                    syntax.finish(result);
                    if syntax.tree().is_some() {
                        highlighter.kept = None;
                    }
                }
                highlighter.ensure_map(Theme::get(cx));
                // Edits that arrived during the parse go into the next parse.
                parse(editor, ParseMode::Background, cx);
                cx.notify();
            })
            .ok();
    }));
}

/// The editor is drawn: its tab is on screen. The first parse of a tab restored out of sight, or
/// the first since its tree went, starts now.
pub fn in_sight(editor: &mut Editor, cx: &mut Context<Editor>) {
    let highlighter = &mut editor.highlighter;
    highlighter.last_drawn = Some(Instant::now());
    if highlighter.wanted || highlighter.syntax.is_none() {
        return;
    }
    highlighter.wanted = true;
    ensure_sweep(cx);
    parse(editor, ParseMode::Background, cx);
}

/// Runs a parse off the UI thread: a native grammar on the background executor, a WebAssembly one —
/// or a language that embeds others — on a thread of its own ([`ParseJob::spawn`]). `None` if the
/// parse never finished (the thread couldn't start).
fn run_in_background(
    job: ParseJob,
    cx: &mut Context<Editor>,
) -> Pin<Box<dyn Future<Output = Option<ParseResult>>>> {
    if job.needs_own_thread() {
        let (sender, receiver) = oneshot::channel();
        job.spawn(move |result| {
            sender.send(result).ok();
        });
        Box::pin(async move { receiver.await.ok() })
    } else {
        let task = cx.background_spawn(async move { job.run() });
        Box::pin(async move { Some(task.await) })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::model::highlighter::{Highlighter, KeptLines};
    use flux_core::{Rope, TextChange};
    use flux_syntax::HighlightSpan;
    use std::path::Path;

    fn highlighter(path: Option<&str>, text: &str) -> Highlighter {
        flux_syntax::standard::register();
        Highlighter::new(path.map(Path::new), &Rope::from_str(text))
    }

    #[test]
    fn language_comes_from_the_path() {
        assert_eq!(
            highlighter(Some("/a/main.rs"), "fn main() {}").status(),
            "Rust"
        );
        assert_eq!(highlighter(Some("/a/App.tsx"), "").status(), "TSX");
        assert_eq!(highlighter(Some("/a/notes.txt"), "").status(), "Plain Text");
        assert_eq!(highlighter(None, "fn main() {}").status(), "Plain Text");
        assert!(highlighter(None, "").syntax.is_none());
    }

    #[test]
    fn huge_files_are_not_highlighted() {
        let big = "x".repeat(MAX_HIGHLIGHT_BYTES + 1);
        let huge = highlighter(Some("/a/big.rs"), &big);
        assert!(huge.syntax.is_none());
        assert_eq!(huge.status(), "Rust (no highlighting)");
        assert!(highlighter(Some("/a/ok.rs"), &big[1..]).syntax.is_some());
    }

    #[test]
    fn new_path_replaces_syntax_only_when_language_changes() {
        flux_syntax::standard::register();
        let text = Rope::from_str("fn main() {}\n");
        let mut h = Highlighter::new(Some(Path::new("/a/notes.txt")), &text);
        assert!(h.syntax.is_none());
        assert!(
            h.set_path(Path::new("/a/main.rs"), &text),
            "txt → rs needs a parse"
        );
        assert_eq!(h.status(), "Rust");
        assert!(
            !h.set_path(Path::new("/b/other.rs"), &text),
            "same language"
        );
        assert!(
            !h.set_path(Path::new("/a/notes.md.txt"), &text),
            "to plain text"
        );
        assert!(h.syntax.is_none());
    }

    /// While a tree that went is parsed again, the kept colors are drawn; an edit drops them.
    #[test]
    fn kept_colors_stand_in_until_an_edit() {
        let text = Rope::from_str("fn main() {}\nlet x = 1;\n");
        let mut h = highlighter(Some("/a/main.rs"), &text.to_string());
        let span = HighlightSpan {
            start: 0,
            end: 2,
            highlight: flux_syntax::Highlight(3),
        };
        h.kept = Some(KeptLines {
            first: 1,
            spans: vec![vec![span]],
        });
        assert_eq!(h.highlight_lines(&text, 0..3), [vec![], vec![span], vec![]]);
        assert_eq!(h.last_lines.get(), (0, 3), "the lines on screen are noted");

        let change = TextChange {
            old_text: text.clone(),
            changes: flux_core::ChangeSet::from_changes(
                text.len_chars(),
                [(0, 0, Some("// \n".into()))],
            ),
        };
        h.edit(&change);
        assert!(h.highlight_lines(&text, 0..3).iter().all(Vec::is_empty));
    }
}
