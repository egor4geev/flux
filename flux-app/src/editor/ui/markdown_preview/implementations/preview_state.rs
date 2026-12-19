//! The preview's state in the editor: the layout, parsing again after edits.

use std::path::Path;
use std::time::{Duration, Instant};

use gpui::prelude::*;
use gpui::{Context, ListOffset, WeakEntity, Window, px};

use crate::base::settings::{self, MarkdownLayout};
use crate::base::{markdown, motion};
use crate::editor::Editor;
use crate::editor::model::markdown_preview::{highlight, parse_document};
use crate::editor::services::markdown_preview::measure_images;
use crate::editor::ui::markdown_preview::{
    EditorAndPreview, EditorOnly, MarkdownState, PreviewOnly, is_markdown,
};

/// The pause after an edit before the preview parses the text again.
const DEBOUNCE: Duration = Duration::from_millis(120);

/// The same place of the list.
pub(in crate::editor::ui::markdown_preview) fn same_offset(a: ListOffset, b: ListOffset) -> bool {
    a.item_ix == b.item_ix && (a.offset_in_item - b.offset_in_item).abs() < px(0.5)
}

/// The layout of the editor's Markdown file, creating its preview state the first time; `None` —
/// not a Markdown file (or an editor that shows no layouts, see [`Editor::shows_layouts`]).
pub(crate) fn layout(editor: &mut Editor, cx: &mut Context<Editor>) -> Option<MarkdownLayout> {
    if !editor.shows_layouts() {
        return None;
    }
    let path = editor.document.path()?;
    if !is_markdown(path) {
        return None;
    }
    if editor.markdown.is_none() {
        let dir = path.parent().map(Path::to_path_buf);
        let text = editor.document.text().to_string();
        editor.markdown = Some(MarkdownState::new(
            &text,
            dir.as_deref(),
            settings::markdown_layout(cx),
        ));
        // Code blocks get their colors off the UI thread.
        schedule(editor, Duration::ZERO, cx);
    }
    editor.markdown.as_ref().map(|state| state.layout)
}

/// The text changed: the preview parses it again after a pause (in Editor Only, once it shows).
pub(crate) fn text_changed(editor: &mut Editor, cx: &mut Context<Editor>) {
    match &mut editor.markdown {
        Some(state) if state.layout == MarkdownLayout::Editor => state.stale = true,
        Some(_) => schedule(editor, DEBOUNCE, cx),
        None => {}
    }
}

/// The theme changed: code blocks get the new colors.
pub(crate) fn theme_changed(editor: &mut Editor, cx: &mut Context<Editor>) {
    if editor.markdown.is_some() {
        schedule(editor, Duration::ZERO, cx);
    }
}

/// Parses the text again after `delay` (a newer call cancels an older one).
fn schedule(editor: &mut Editor, delay: Duration, cx: &mut Context<Editor>) {
    let task = cx.spawn(async move |this: WeakEntity<Editor>, cx| {
        if !delay.is_zero() {
            cx.background_executor().timer(delay).await;
        }
        let Ok((text, dir, scopes)) = this.update(cx, |editor, cx| {
            let dir = editor
                .document
                .path()
                .and_then(Path::parent)
                .map(Path::to_path_buf);
            (
                editor.document.text().to_string(),
                dir,
                markdown::scopes(cx),
            )
        }) else {
            return;
        };
        let doc = cx
            .background_spawn(async move {
                let mut doc = parse_document(&text);
                measure_images(&mut doc, dir.as_deref());
                highlight(&mut doc, &scopes);
                doc
            })
            .await;
        this.update(cx, |editor, cx| {
            if let Some(state) = &mut editor.markdown {
                state.replace(doc);
                state.parse = None;
                cx.notify();
            }
        })
        .ok();
    });
    if let Some(state) = &mut editor.markdown {
        state.parse = Some(task);
    }
}

/// Switches the layout of the editor's Markdown file; it becomes the default of the next one.
pub(crate) fn set_layout(
    editor: &mut Editor,
    layout: MarkdownLayout,
    window: &mut Window,
    cx: &mut Context<Editor>,
) {
    let Some(state) = &mut editor.markdown else {
        return;
    };
    let mut reparse = false;
    if state.layout != layout {
        state.switched = motion::enabled().then(|| (Instant::now(), state.layout));
        state.glide = None;
        state.layout = layout;
        state.synced.set(None);
        settings::set_markdown_layout(layout, cx);
        reparse = std::mem::take(&mut state.stale) && layout != MarkdownLayout::Editor;
    }
    if reparse {
        schedule(editor, Duration::ZERO, cx);
    }
    // The keyboard stays with the file whatever it shows.
    window.focus(&editor.focus_handle);
    editor.autoscroll = Some(crate::editor::Autoscroll::Fit);
    cx.notify();
}

/// The actions of a Markdown file's editor in every layout: the three layouts.
pub(crate) fn layout_actions<E: InteractiveElement>(element: E, cx: &mut Context<Editor>) -> E {
    element
        .on_action(cx.listener(|editor, _: &EditorOnly, window, cx| {
            set_layout(editor, MarkdownLayout::Editor, window, cx)
        }))
        .on_action(cx.listener(|editor, _: &EditorAndPreview, window, cx| {
            set_layout(editor, MarkdownLayout::Split, window, cx)
        }))
        .on_action(cx.listener(|editor, _: &PreviewOnly, window, cx| {
            set_layout(editor, MarkdownLayout::Preview, window, cx)
        }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_layout_default_persists() {
        let settings = crate::base::settings::Settings::default();
        assert_eq!(settings.markdown_layout, MarkdownLayout::Split);
    }
}
