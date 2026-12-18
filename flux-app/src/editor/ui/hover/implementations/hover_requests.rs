//! Asking the server what is under the mouse or the caret, and the problem there.

use std::ops::Range;
use std::time::Instant;

use flux_core::movement;
use flux_core::text::{CharClass, char_class};
use flux_lsp::lsp_types::request::HoverRequest;
use flux_lsp::lsp_types::{
    HoverContents, HoverParams, HoverProviderCapability, MarkedString, TextDocumentIdentifier,
    TextDocumentPositionParams,
};
use flux_syntax::language_for_path;
use gpui::{Context, Pixels, Point, Task};

use crate::base::markdown::{self, Block, CodeBlock};
use crate::base::motion;
use crate::editor::diagnostics::Diagnostic;
use crate::editor::ui::hover::{Popup, Trigger, plugin_link_at, request_link_tooltip};
use crate::editor::{Editor, lsp};
use crate::i18n::tr;

/// F1: the popup for the symbol at the cursor (at the end of a word — for that word); F1 again
/// hides it.
pub(in crate::editor::ui::hover) fn show_at_cursor(editor: &mut Editor, cx: &mut Context<Editor>) {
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
    editor.hover.popup = Some(Popup {
        id,
        trigger: Trigger::Keyboard,
        range,
        selection: editor.document.selection().clone(),
        diagnostics,
        blocks: Vec::new(),
        request: None,
        link_blocks: Vec::new(),
        link_waiting: false,
        blocks_since: None,
        link_since: None,
    });
    cx.notify();
}

/// Shows the popup for `position`: the diagnostics there right away, the server's hover when it
/// answers. Nothing to show — nothing shown (F1 says so in the status bar).
pub(in crate::editor::ui::hover) fn show(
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
    let hover = &mut editor.hover;
    hover.popup = Some(Popup {
        id,
        trigger,
        range,
        selection: editor.document.selection().clone(),
        diagnostics,
        blocks: Vec::new(),
        request,
        link_blocks: Vec::new(),
        link_waiting,
        blocks_since: None,
        link_since: None,
    });
    hover.hide_task = None;
    hover.over_popup = false;
    cx.notify();
}

/// `textDocument/hover` at `position` of the document's servers that provide it — the main one and
/// the helpers (plugin API 0.4 `secondary`), whose contents follow the main server's under a rule;
/// what has come within [`crate::editor::lsp::MERGE_DEADLINE`] shows, a later answer joins it. The answer
/// is prepared (Markdown parsed, code highlighted) in the background.
pub(in crate::editor::ui::hover) fn request(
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
    let responses: Vec<_> = servers
        .into_iter()
        .enumerate()
        .map(|(index, (server, uri))| {
            let params = HoverParams {
                text_document_position_params: TextDocumentPositionParams {
                    text_document: TextDocumentIdentifier { uri },
                    position: at,
                },
                work_done_progress_params: Default::default(),
            };
            let response = server.request::<HoverRequest>(params);
            async move { (index, response.await.ok().flatten()) }
        })
        .collect();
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

/// The servers' hovers so far, joined in their order ([`flux_lsp::merge::hovers`]): blocks and the
/// range of the symbol.
async fn prepare(
    answers: &[(usize, Option<flux_lsp::lsp_types::Hover>)],
    text: &flux_core::Rope,
    language: Option<std::sync::Arc<flux_syntax::Language>>,
    scopes: Vec<String>,
    cx: &mut gpui::AsyncApp,
) -> (Vec<Block>, Option<Range<usize>>) {
    let mut ordered: Vec<_> = answers.to_vec();
    ordered.sort_by_key(|(index, _)| *index);
    let hover =
        flux_lsp::merge::hovers(ordered.into_iter().filter_map(|(_, hover)| hover).collect());
    let range = hover
        .as_ref()
        .and_then(|hover| hover.range)
        .map(|range| flux_lsp::position::range_from_lsp(text, range));
    let blocks = match hover {
        Some(hover) => {
            cx.background_executor()
                .spawn(async move {
                    let mut blocks = hover_blocks(hover.contents);
                    markdown::highlight(&mut blocks, language, &scopes);
                    blocks
                })
                .await
        }
        None => Vec::new(),
    };
    (blocks, range)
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

fn hover_blocks(contents: HoverContents) -> Vec<Block> {
    let mut blocks = match contents {
        HoverContents::Scalar(marked) => marked_blocks(marked),
        HoverContents::Array(items) => {
            let mut blocks = Vec::new();
            for marked in items {
                blocks.push(Block::Rule);
                blocks.extend(marked_blocks(marked));
            }
            blocks
        }
        HoverContents::Markup(content) => markdown::markup(&content),
    };
    markdown::tidy(&mut blocks);
    blocks
}

fn marked_blocks(marked: MarkedString) -> Vec<Block> {
    match marked {
        MarkedString::String(text) => markdown::parse(&text),
        MarkedString::LanguageString(code) => vec![Block::Code(CodeBlock {
            language: Some(code.language.to_ascii_lowercase()),
            text: code.value.trim_end_matches('\n').to_string(),
            highlights: Vec::new(),
        })],
    }
}

/// The character under a point of the window: over the text of a row, not past its end.
pub(in crate::editor::ui::hover) fn position_under(
    editor: &Editor,
    point: Point<Pixels>,
) -> Option<usize> {
    editor
        .layout
        .as_ref()?
        .char_at_point(editor.document.text(), point)
}

/// What a pause of the mouse at `pos` is about: a plugin's link with a tooltip (all of it), else
/// the symbol there.
pub(in crate::editor::ui::hover) fn hover_range(
    editor: &Editor,
    pos: usize,
) -> Option<Range<usize>> {
    match plugin_link_at(editor, pos) {
        Some((range, link)) if link.tooltip => Some(range),
        _ => symbol_range(editor, pos),
    }
}

/// The symbol at `pos`: its word, or the character itself if a diagnostic is there.
fn symbol_range(editor: &Editor, pos: usize) -> Option<Range<usize>> {
    word_at(editor, pos)
        .or_else(|| (!editor.diagnostics.at(pos).is_empty()).then_some(pos..pos + 1))
}

pub(in crate::editor::ui::hover) fn word_at(editor: &Editor, pos: usize) -> Option<Range<usize>> {
    let text = editor.document.text();
    (char_class(text.char(pos)) == CharClass::Word).then(|| {
        let word = movement::word_range_at(text, pos);
        word.from()..word.to()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use flux_lsp::lsp_types::{LanguageString, MarkupContent, MarkupKind};

    #[test]
    fn hover_contents_of_every_shape_become_blocks() {
        let markup = HoverContents::Markup(MarkupContent {
            kind: MarkupKind::Markdown,
            value: "```rust\nfn len(&self) -> usize\n```\n\n---\n\nReturns the length.".into(),
        });
        let blocks = hover_blocks(markup);
        assert_eq!(blocks.len(), 3, "{blocks:#?}");
        assert!(matches!(&blocks[0], Block::Code(code) if code.text == "fn len(&self) -> usize"));
        assert_eq!(blocks[1], Block::Rule);

        // Old-style marked strings: a code block and Markdown, separated; no leading rule.
        let array = HoverContents::Array(vec![
            MarkedString::LanguageString(LanguageString {
                language: "Go".into(),
                value: "func Println(a ...any)\n".into(),
            }),
            MarkedString::String("Println formats.".into()),
        ]);
        let blocks = hover_blocks(array);
        assert_eq!(blocks.len(), 3, "{blocks:#?}");
        assert!(
            matches!(&blocks[0], Block::Code(code) if code.language.as_deref() == Some("go")
                && code.text == "func Println(a ...any)")
        );
        assert_eq!(blocks[1], Block::Rule);

        let plain = HoverContents::Markup(MarkupContent {
            kind: MarkupKind::PlainText,
            value: "x: *int".into(),
        });
        assert!(
            matches!(&hover_blocks(plain)[0], Block::Paragraph(spans) if spans[0].text == "x: *int")
        );
        let empty = HoverContents::Scalar(MarkedString::String("  \n".into()));
        assert!(hover_blocks(empty).is_empty());
    }
}
