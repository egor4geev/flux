//! Highlighting of the editor's document: the parse tree, its parsing in the background, and the
//! mapping of captures to theme scopes.
//!
//! The parse cycle ([`parse`]):
//! - after an edit — first synchronously, with the budget [`SYNC_PARSE_BUDGET`]: it usually
//!   finishes in time, and the frame is drawn right away with fresh highlighting;
//! - if it didn't finish in time, or this is a file open, a language change, or a re-parse — the
//!   parse goes to the background executor; when it completes: `finish`, a re-parse if there were
//!   edits in the meantime, and a redraw;
//! - until the parse is ready, highlighting is taken from the old tree shifted by the edits
//!   (`Syntax::edit`), so there is no flicker.
//!
//! A plugin's WebAssembly grammar (stage 8.3) is never parsed on the UI thread, and each of its
//! parses runs on a thread of its own instead of the background executor: its scanner is a plugin's
//! code that may never return, and then flux-syntax's watchdog marks the grammar failed and only
//! that thread is stuck.
//!
//! Trees cost memory — about 28 bytes per byte of the file (release 0.9.0: 40 tabs held 132 MB) —
//! so only tabs that were on screen have one ([`in_sight`]): a tab restored out of sight is parsed
//! when first shown, and a tab out of sight for [`RELEASE_AFTER`] that isn't among the
//! [`KEEP_RECENT`] drawn last lets its tree go (a sweep, [`ensure_sweep`]). The colors of the lines
//! around the ones last on screen are kept then, and drawn until the new parse is in: a tab shown
//! again doesn't flash plain text.
//!
//! The highlight query is compiled in the background (`ParseJob::run`), so [`HighlightMap`] is
//! built only after a background parse, via `try_new` — one for the document's language and one
//! for each language embedded in it (injections, plugin API 0.4). A language that embeds others
//! is parsed off the UI thread on a thread of its own, like a WebAssembly grammar: the embedded
//! languages are plugins' grammars.

use std::cell::Cell;
use std::future::Future;
use std::ops::Range;
use std::path::Path;
use std::pin::Pin;
use std::sync::Arc;
use std::time::{Duration, Instant};

use flux_core::{Rope, TextChange};
use flux_syntax::{
    HighlightMap, HighlightSpan, Language, ParseJob, ParseResult, Syntax, language_for_path,
};
use futures::channel::oneshot;
use gpui::{App, AppContext, Context, Entity, Task};

use crate::base::theme::Theme;
use crate::editor::Editor;
use crate::i18n::{tr, trf};
use crate::workspace::Workspace;

/// Files larger than this get no highlighting: parse time and tree memory grow with the file size.
pub const MAX_HIGHLIGHT_BYTES: usize = 10 * 1024 * 1024;

/// How long a parse may take on the UI thread right after an edit.
pub const SYNC_PARSE_BUDGET: Duration = Duration::from_millis(1);

/// A tab out of sight this long lets its tree go (unless it is among the [`KEEP_RECENT`] drawn
/// last); it is parsed again when shown.
pub const RELEASE_AFTER: Duration = Duration::from_secs(10 * 60);

/// This many tabs drawn last keep their trees, however long ago they were on screen.
pub const KEEP_RECENT: usize = 10;

/// The colors kept for this many lines above and below the ones last on screen, when the tree goes.
const KEPT_MARGIN: usize = 100;

/// When a parse is started.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParseMode {
    /// Right after an edit: first synchronously within the budget; if it doesn't finish in time, in
    /// the background.
    AfterEdit,
    /// Opening a file, a language change, a re-parse after a background parse: background only.
    Background,
}

pub struct Highlighter {
    /// The language from the file path, even if highlighting is off because of the file size.
    language: Option<Arc<Language>>,
    /// [`flux_syntax::generation`] when the language was looked up: when plugins add or remove
    /// languages, the document looks its language up again ([`Highlighter::languages_changed`]).
    generation: u64,
    syntax: Option<Syntax>,
    /// capture → scope of the current theme, for the document's language and the embedded ones;
    /// they appear after the background parse that compiles their queries.
    maps: Vec<HighlightMap>,
    /// The background parse. Dropping it cancels it: the tab was closed or the language changed.
    parse_task: Option<Task<()>>,
    /// The tab was on screen since its tree last went (or since it opened): parses run. Until
    /// then edits are only noted, and the parse waits for the tab to be drawn ([`in_sight`]).
    wanted: bool,
    /// When the editor was last drawn; `None` — never since its syntax was set up.
    last_drawn: Option<Instant>,
    /// The lines the drawing last asked for (those on screen): `(first, end)`.
    last_lines: Cell<(usize, usize)>,
    /// The colors of the lines around those last on screen, kept when the tree went: drawn until
    /// the new parse is in. An edit or a theme change drops them.
    kept: Option<KeptLines>,
}

/// The highlighting of lines `first..first + spans.len()`, kept from a tree that went.
struct KeptLines {
    first: usize,
    spans: Vec<Vec<HighlightSpan>>,
}

impl Highlighter {
    /// The language is determined by the path; an unnamed document and files larger than
    /// [`MAX_HIGHLIGHT_BYTES`] have no highlighting.
    pub fn new(path: Option<&Path>, text: &Rope) -> Self {
        let generation = flux_syntax::generation();
        let language = path.and_then(language_for_path);
        let syntax = language
            .clone()
            .filter(|_| text.len_bytes() <= MAX_HIGHLIGHT_BYTES)
            .map(Syntax::new);
        Self {
            language,
            generation,
            syntax,
            maps: Vec::new(),
            parse_task: None,
            wanted: false,
            last_drawn: None,
            last_lines: Cell::new((0, 0)),
            kept: None,
        }
    }

    /// The language of the tree and its nodes (the memory report); `None` without a syntax.
    pub fn tree_facts(&self) -> Option<(String, usize)> {
        let syntax = self.syntax.as_ref()?;
        Some((syntax.language().name().to_string(), syntax.node_count()))
    }

    /// The label for the status bar.
    pub fn status(&self) -> String {
        match (&self.language, &self.syntax) {
            (None, _) => tr("Plain Text").into(),
            // A grammar that couldn't be loaded or got stuck: the plugin's log says why.
            (Some(language), Some(_)) if language.grammar_failed() => {
                trf("{0} (no highlighting)", &[&language.display_name()])
            }
            (Some(language), Some(_)) => language.display_name().into(),
            (Some(language), None) => trf("{0} (no highlighting)", &[&language.display_name()]),
        }
    }

    /// A change to the document text: cheap, it only shifts tree nodes.
    pub fn edit(&mut self, change: &TextChange) {
        self.kept = None;
        if let Some(syntax) = &mut self.syntax {
            syntax.edit(&change.old_text, &change.changes);
        }
    }

    /// The document got a path ("Save As"). If the language changed, the syntax is set up anew;
    /// `true` means a parse is needed.
    pub fn set_path(&mut self, path: &Path, text: &Rope) -> bool {
        if language_for_path(path) == self.language {
            return false;
        }
        *self = Self::new(Some(path), text);
        self.syntax.is_some()
    }

    /// The document's language as registered now (plugins turned on or off, installed, removed).
    /// If it changed, the syntax is set up anew; `true` means a parse is needed.
    pub fn languages_changed(&mut self, path: Option<&Path>, text: &Rope) -> bool {
        let generation = flux_syntax::generation();
        if generation == self.generation {
            return false;
        }
        self.generation = generation;
        if path.and_then(language_for_path) == self.language {
            // The same language, but one it embeds may have come or gone.
            let Some(syntax) = &mut self.syntax else {
                return false;
            };
            syntax.languages_changed();
            self.maps
                .retain(|map| flux_syntax::languages().contains(map.language()));
            return syntax.needs_parse();
        }
        *self = Self::new(path, text);
        self.syntax.is_some()
    }

    /// Spans of the visible lines; empty until there is a tree or a mapping to the theme. While a
    /// tree that went is parsed again, the colors kept from it.
    pub fn highlight_lines(&self, text: &Rope, lines: Range<usize>) -> Vec<Vec<HighlightSpan>> {
        self.last_lines.set((lines.start, lines.end));
        match &self.syntax {
            Some(syntax) if syntax.tree().is_none() => self.kept_lines(lines),
            Some(syntax) if !self.maps.is_empty() => {
                syntax.highlight_lines(text, lines, &self.maps)
            }
            _ => Vec::new(),
        }
    }

    /// The kept colors of `lines`; none for lines out of the kept piece.
    fn kept_lines(&self, lines: Range<usize>) -> Vec<Vec<HighlightSpan>> {
        let Some(kept) = &self.kept else {
            return Vec::new();
        };
        lines
            .map(|line| {
                line.checked_sub(kept.first)
                    .and_then(|index| kept.spans.get(index))
                    .cloned()
                    .unwrap_or_default()
            })
            .collect()
    }

    /// Rebuilds the mapping of captures to theme scopes (the theme changed). Until a language's
    /// query is compiled in the background, it has no mapping.
    pub fn refresh_map(&mut self, theme: &Theme) {
        self.kept = None;
        self.maps.clear();
        self.ensure_map(theme);
    }

    /// Adds the mappings of the languages that have none yet: the document's and the embedded
    /// ones whose queries are compiled.
    fn ensure_map(&mut self, theme: &Theme) {
        let Some(syntax) = &self.syntax else {
            return;
        };
        let missing: Vec<Arc<Language>> = syntax
            .languages()
            .into_iter()
            .filter(|language| !self.maps.iter().any(|map| map.language() == language))
            .collect();
        if missing.is_empty() {
            return;
        }
        let scopes = theme.syntax_scopes();
        for language in missing {
            if let Some(map) = HighlightMap::try_new(&language, &scopes) {
                self.maps.push(map);
            }
        }
    }
}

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

/// Lets the tree of a tab long out of sight go, keeping the colors of the lines around those last
/// on screen. Not while a parse runs (the tab was just shown or edited).
fn release_tree(editor: &mut Editor, _cx: &mut Context<Editor>) {
    let text = editor.document.text();
    let highlighter = &mut editor.highlighter;
    let Some(syntax) = &mut highlighter.syntax else {
        return;
    };
    if syntax.tree().is_none() || syntax.is_parsing() {
        return;
    }
    let (shown_first, shown_end) = highlighter.last_lines.get();
    let first = shown_first.saturating_sub(KEPT_MARGIN);
    let end = (shown_end + KEPT_MARGIN).min(text.len_lines());
    let spans = if highlighter.maps.is_empty() {
        Vec::new()
    } else {
        syntax.highlight_lines(text, first..end, &highlighter.maps)
    };
    highlighter.kept = Some(KeptLines { first, spans });
    syntax.release();
    highlighter.parse_task = None;
    highlighter.wanted = false;
}

/// How long a tab may stay out of sight with its tree: [`RELEASE_AFTER`]; scenarios may shorten it
/// (`FLUX_SCENARIO_TREE_RELEASE`, seconds).
fn release_after() -> Duration {
    #[cfg(feature = "scenario")]
    if let Some(secs) = std::env::var("FLUX_SCENARIO_TREE_RELEASE")
        .ok()
        .and_then(|value| value.parse::<u64>().ok())
    {
        return Duration::from_secs(secs);
    }
    RELEASE_AFTER
}

/// The sweep of the tabs' trees: one for the application.
struct TreeSweep {
    _task: Task<()>,
}

impl gpui::Global for TreeSweep {}

/// Starts the sweep once, with the first tab drawn: every tenth of [`release_after`] it looks at
/// the open tabs ([`sweep`]).
fn ensure_sweep(cx: &mut App) {
    if cx.has_global::<TreeSweep>() {
        return;
    }
    let every = release_after() / 10;
    let task = cx.spawn(async move |cx| {
        loop {
            cx.background_executor().timer(every).await;
            if cx.update(sweep).is_err() {
                break;
            }
        }
    });
    cx.set_global(TreeSweep { _task: task });
}

/// The trees of the tabs out of sight for [`release_after`] go, except for the [`KEEP_RECENT`]
/// drawn last. A tab counts as on screen while a window drew it in its last frame.
fn sweep(cx: &mut App) {
    let now = Instant::now();
    let mut tabs: Vec<(Entity<Editor>, Instant)> = Vec::new();
    for handle in cx.windows() {
        let Some(window) = handle.downcast::<Workspace>() else {
            continue;
        };
        let Ok(workspace) = window.read(cx) else {
            continue;
        };
        for editor in workspace.editors(cx) {
            let seen = if cx.entity_drawn(editor.entity_id()) {
                Some(now)
            } else {
                editor.read(cx).highlighter.last_drawn
            };
            if let Some(seen) = seen {
                tabs.push((editor, seen));
            }
        }
    }
    let release_after = release_after();
    for (editor, _) in release_list(tabs, now, release_after) {
        editor.update(cx, release_tree);
    }
}

/// The tabs whose trees go: out of sight for `release_after` and not among the [`KEEP_RECENT`]
/// drawn last.
fn release_list<T>(
    mut tabs: Vec<(T, Instant)>,
    now: Instant,
    release_after: Duration,
) -> Vec<(T, Instant)> {
    tabs.sort_by_key(|(_, seen)| std::cmp::Reverse(*seen));
    tabs.into_iter()
        .skip(KEEP_RECENT)
        .filter(|(_, seen)| now.saturating_duration_since(*seen) >= release_after)
        .collect()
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

    /// Out of sight long enough and not among the ones drawn last: their trees go.
    #[test]
    fn trees_go_from_old_tabs_beyond_the_recent_ones() {
        let now = Instant::now();
        let ago = |minutes: u64| now - Duration::from_secs(minutes * 60);
        // 12 tabs: two drawn just now, ten drawn 11–20 minutes ago.
        let mut tabs: Vec<(usize, Instant)> = vec![(100, now), (101, ago(1))];
        tabs.extend((0..10).map(|tab| (tab, ago(11 + tab as u64))));
        let released: Vec<usize> = release_list(tabs, now, RELEASE_AFTER)
            .into_iter()
            .map(|(tab, _)| tab)
            .collect();
        // The ten drawn last keep theirs (100, 101 and 0..=7); 8 and 9 are older.
        assert_eq!(released, [8, 9]);

        // Recent enough: kept even beyond the ten.
        let tabs: Vec<(usize, Instant)> = (0..15).map(|tab| (tab, ago(2))).collect();
        assert!(release_list(tabs, now, RELEASE_AFTER).is_empty());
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

    #[test]
    fn no_spans_before_the_first_parse() {
        flux_syntax::standard::register();
        let text = Rope::from_str("fn main() {}\n");
        let h = Highlighter::new(Some(Path::new("/a/main.rs")), &text);
        assert!(h.highlight_lines(&text, 0..2).is_empty());
    }
}
