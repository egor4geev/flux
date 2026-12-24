//! Asking the server what is under the mouse or the caret, and the problem there.

use std::ops::Range;
use std::time::{Duration, Instant};

use flux_core::movement;
use flux_core::text::{CharClass, char_class};
use flux_lsp::lsp_types::HoverProviderCapability;
use flux_syntax::language_for_path;
use gpui::{Context, Pixels, Point, Task};

use crate::diagnostics::{Diagnostic, Severity};
use crate::model::hover::prepare;
use crate::services::hover::request_hovers;
use crate::ui::code_actions::request_fix;
use crate::ui::hover::{Popup, Trigger, plugin_link_at, request_link_tooltip};
use crate::{Editor, lsp};
use flux_base::i18n::tr;
use flux_base::markdown::{self, Block};
use flux_base::motion;

/// The fixes of this many problems at one place are asked for.
const MAX_FIXED_PROBLEMS: usize = 3;

const LOADING_DELAY: Duration = Duration::from_millis(300);

/// F1: the popup for the symbol at the cursor (at the end of a word — for that word); F1 again
/// hides it.
pub(in crate::ui::hover) fn show_at_cursor(editor: &mut Editor, cx: &mut Context<Editor>) {
    let text = editor.document.text();
    let len = text.len_chars();
    let head = editor.document.selection().primary().head;
    let is_word = |pos: usize| pos < len && char_class(text.char(pos)) == CharClass::Word;
    let position = if !is_word(head) && head > 0 && is_word(head - 1) {
        head - 1
    } else {
        head
    };
    if let Some(popup) = &editor.hover.popup
        && popup.trigger == Trigger::Keyboard
        && popup.selection == *editor.document.selection()
    {
        editor.hover.popup = None;
        cx.notify();
        return;
    }
    // A plugin's link is the symbol whole (`TRACK-142`, not `142`).
    let range = if let Some((range, _)) = plugin_link_at(editor, position) {
        range
    } else if is_word(position) {
        let word = movement::word_range_at(text, position);
        word.from()..word.to()
    } else {
        position..(position + 1).min(len)
    };
    show(editor, position, range, Trigger::Keyboard, cx);
}

/// F2 / ⇧F2 went to the problem at `position`: its popup at the caret — the problem only, with its
/// actions; hidden by Esc, typing and caret moves.
pub fn show_problem(editor: &mut Editor, position: usize, cx: &mut Context<Editor>) {
    let diagnostics: Vec<Diagnostic> = editor
        .diagnostics
        .at(position)
        .into_iter()
        .cloned()
        .collect();
    let Some(first) = diagnostics.first() else {
        return;
    };
    let len = editor.document.text().len_chars();
    let range = if first.range.is_empty() {
        position..(position + 1).min(len.max(position + 1))
    } else {
        first.range.clone()
    };
    let id = editor.hover.next_id;
    editor.hover.next_id += 1;
    editor.hover.pending = None;
    editor.hover.hide_task = None;
    editor.hover.over_popup = false;
    let selection = editor.document.selection().clone();
    let mut popup = Popup::new(id, Trigger::Keyboard, range, selection, diagnostics);
    popup.tasks = request_fixes(editor, id, &popup.diagnostics, cx);
    editor.hover.popup = Some(popup);
    cx.notify();
}

/// Shows the popup for `position`: the diagnostics there right away, the server's hover when it
/// answers. Nothing to show — nothing shown (F1 says so in the status bar).
pub(in crate::ui::hover) fn show(
    editor: &mut Editor,
    position: usize,
    range: Range<usize>,
    trigger: Trigger,
    cx: &mut Context<Editor>,
) {
    let diagnostics: Vec<Diagnostic> = editor
        .diagnostics
        .at(position)
        .into_iter()
        .cloned()
        .collect();
    let id = editor.hover.next_id;
    editor.hover.next_id += 1;
    let request = request(editor, position, id, cx);
    let link_waiting = request_link_tooltip(editor, position, id, cx);
    if request.is_none() && diagnostics.is_empty() && !link_waiting {
        editor.hover.popup = None;
        if trigger == Trigger::Keyboard {
            editor.show_status(tr("No documentation").into(), cx);
        }
        return;
    }
    let selection = editor.document.selection().clone();
    let mut popup = Popup::new(id, trigger, range, selection, diagnostics);
    popup.tasks = request_fixes(editor, id, &popup.diagnostics, cx);
    if trigger == Trigger::Keyboard && request.is_some() {
        popup.tasks.push(say_loading(id, cx));
    }
    popup.request = request;
    popup.link_waiting = link_waiting;
    let hover = &mut editor.hover;
    hover.popup = Some(popup);
    hover.hide_task = None;
    hover.over_popup = false;
    cx.notify();
}

/// Asks for the best fix of each of the first problems: its link joins the problem's.
fn request_fixes(
    editor: &Editor,
    id: usize,
    diagnostics: &[Diagnostic],
    cx: &mut Context<Editor>,
) -> Vec<Task<()>> {
    let problems = diagnostics.iter().enumerate().take(MAX_FIXED_PROBLEMS);
    problems
        .filter(|(_, problem)| problem.severity != Severity::Hint)
        .filter_map(|(index, problem)| {
            let fix = request_fix(editor, problem)?;
            Some(cx.spawn(async move |this, cx| {
                let Some(fix) = fix.await else {
                    return;
                };
                this.update(cx, |editor, cx| {
                    let popup = editor.hover.popup.as_mut().filter(|popup| popup.id == id);
                    if let Some(popup) = popup {
                        popup.fixes[index] = Some(fix);
                        cx.notify();
                    }
                })
                .ok();
            }))
        })
        .collect()
}

/// F1 is answered in a moment as a rule; when it isn't, the popup shows that it waits.
fn say_loading(id: usize, cx: &mut Context<Editor>) -> Task<()> {
    cx.spawn(async move |this, cx| {
        cx.background_executor().timer(LOADING_DELAY).await;
        this.update(cx, |editor, cx| {
            let popup = editor.hover.popup.as_mut().filter(|popup| popup.id == id);
            if let Some(popup) = popup.filter(|popup| popup.request.is_some()) {
                popup.loading = true;
                cx.notify();
            }
        })
        .ok();
    })
}

/// `textDocument/hover` at `position` of the document's servers that provide it — the main one and
/// the helpers (plugin API 0.4 `secondary`), whose contents follow the main server's under a rule;
/// what has come within [`crate::lsp::MERGE_DEADLINE`] shows, a later answer joins it. The answer
/// is prepared (Markdown parsed, code highlighted) in the background.
pub(in crate::ui::hover) fn request(
    editor: &Editor,
    position: usize,
    id: usize,
    cx: &mut Context<Editor>,
) -> Option<Task<()>> {
    let servers = lsp::merged_servers(editor, |capabilities| match &capabilities.hover_provider {
        Some(HoverProviderCapability::Simple(supported)) => *supported,
        Some(HoverProviderCapability::Options(_)) => true,
        None => false,
    });
    if servers.is_empty() {
        return None;
    }
    let text = editor.document.text().clone();
    let at = flux_lsp::position::to_lsp(&text, position);
    let responses = request_hovers(servers, at);
    let language = editor.document.path().and_then(language_for_path);
    let scopes = markdown::scopes(cx);
    Some(cx.spawn(async move |this, cx| {
        use futures::{FutureExt, StreamExt};
        let mut pending: futures::stream::FuturesUnordered<_> = responses.into_iter().collect();
        let mut deadline = cx.background_executor().timer(lsp::MERGE_DEADLINE).fuse();
        let mut answers = Vec::new();
        // Until the deadline the answers wait for each other; after it each shows at once.
        let mut waiting = true;
        let mut fresh = false;
        loop {
            futures::select_biased! {
                answer = pending.next() => match answer {
                    Some(answer) => {
                        answers.push(answer);
                        fresh = true;
                    }
                    None => break,
                },
                _ = deadline => waiting = false,
            }
            if !waiting && fresh && !pending.is_empty() {
                fresh = false;
                let (blocks, range) =
                    prepare(&answers, &text, language.clone(), scopes.clone(), cx).await;
                let shown = this.update(cx, |editor, cx| {
                    received(editor, id, blocks, range, false, cx)
                });
                if shown.is_err() {
                    return;
                }
            }
        }
        let (blocks, range) = prepare(&answers, &text, language, scopes, cx).await;
        this.update(cx, |editor, cx| {
            received(editor, id, blocks, range, true, cx)
        })
        .ok();
    }))
}

/// The servers' hover for the popup `id` (`last` — all of it, nothing more will come).
fn received(
    editor: &mut Editor,
    id: usize,
    blocks: Vec<Block>,
    range: Option<Range<usize>>,
    last: bool,
    cx: &mut Context<Editor>,
) {
    let Some(popup) = editor.hover.popup.as_mut().filter(|popup| popup.id == id) else {
        return;
    };
    if last {
        popup.request = None;
    }
    popup.loading &= !last && blocks.is_empty();
    if !blocks.is_empty() && popup.has_content() && motion::enabled() {
        popup.blocks_since = Some(Instant::now());
    }
    popup.blocks = blocks;
    // The server knows the symbol better than our word boundaries (`r#type`, `a::b`); a plugin's
    // link keeps its own.
    if let Some(range) = range.filter(|range| {
        !range.is_empty()
            && range.contains(&popup.range.start)
            && !popup.link_waiting
            && popup.link_blocks.is_empty()
    }) {
        popup.range = range;
    }
    if last
        && popup.blocks.is_empty()
        && popup.diagnostics.is_empty()
        && popup.link_blocks.is_empty()
        && !popup.link_waiting
    {
        let keyboard = popup.trigger == Trigger::Keyboard;
        editor.hover.popup = None;
        if keyboard {
            editor.show_status(tr("No documentation").into(), cx);
        }
    }
    cx.notify();
}

/// The character under a point of the window: over the text of a row, not past its end.
pub(in crate::ui::hover) fn position_under(editor: &Editor, point: Point<Pixels>) -> Option<usize> {
    editor
        .layout
        .as_ref()?
        .char_at_point(editor.document.text(), point)
}
