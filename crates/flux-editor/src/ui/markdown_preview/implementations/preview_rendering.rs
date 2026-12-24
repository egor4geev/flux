//! Drawing the preview alone or beside the text.

use std::cell::Cell;
use std::path::Path;
use std::rc::Rc;

use gpui::prelude::*;
use gpui::{AnyElement, App, Context, Div, ListOffset, Window, canvas, div, list, px};

use crate::Editor;
use crate::model::markdown_preview::{anchors, block_at_line};
use crate::ui::markdown_preview::{
    CONTEXT, Ctx, SCROLL_STEP, ScrollDown, ScrollHow, ScrollPageDown, ScrollPageUp, ScrollToBottom,
    ScrollToTop, ScrollUp, TEXT_LINE, TEXT_SIZE, advance_glide, arriving, layout_actions,
    layout_switch, render_item, reveal_text, scroll,
};
use flux_base::components::RADIUS_SM;
use flux_base::i18n::tr;
use flux_base::settings::MarkdownLayout;
use flux_base::theme::{self, Theme};

/// The readable column of the preview and the space around it.
pub(in crate::ui::markdown_preview) const COLUMN_MAX_WIDTH: f32 = 700.;

pub(in crate::ui::markdown_preview) const INSET_X: f32 = 30.;

pub(in crate::ui::markdown_preview) const INSET_TOP: f32 = 22.;

pub(in crate::ui::markdown_preview) const INSET_BOTTOM: f32 = 60.;

/// The editor in Preview Only: the preview takes the whole area, the keys scroll it, ⌘S saves.
pub fn render_preview_only(
    editor: &mut Editor,
    window: &mut Window,
    cx: &mut Context<Editor>,
) -> AnyElement {
    let root = div()
        .key_context(CONTEXT)
        .track_focus(&editor.focus_handle)
        .size_full()
        .relative()
        .flex()
        .on_action(cx.listener(|editor, _: &crate::Save, _, cx| editor.save(cx).detach()))
        .on_action(cx.listener(|editor, _: &ScrollUp, _, cx| {
            scroll(editor, ScrollHow::By(-SCROLL_STEP), cx)
        }))
        .on_action(cx.listener(|editor, _: &ScrollDown, _, cx| {
            scroll(editor, ScrollHow::By(SCROLL_STEP), cx)
        }))
        .on_action(
            cx.listener(|editor, _: &ScrollPageUp, _, cx| scroll(editor, ScrollHow::Page(-1.), cx)),
        )
        .on_action(
            cx.listener(|editor, _: &ScrollPageDown, _, cx| {
                scroll(editor, ScrollHow::Page(1.), cx)
            }),
        )
        .on_action(cx.listener(|editor, _: &ScrollToTop, _, cx| scroll(editor, ScrollHow::Top, cx)))
        .on_action(
            cx.listener(|editor, _: &ScrollToBottom, _, cx| scroll(editor, ScrollHow::Bottom, cx)),
        );
    // Commands about the text (find, replace, go to line) show it first: Editor and Preview, and
    // the window goes on with the command.
    let root = root
        .on_action(
            cx.listener(|editor, _: &flux_base::find_bar::Deploy, window, cx| {
                reveal_text(editor, window, cx)
            }),
        )
        .on_action(cx.listener(
            |editor, _: &flux_base::find_bar::DeployReplace, window, cx| {
                reveal_text(editor, window, cx)
            },
        ))
        .on_action(
            cx.listener(|editor, _: &crate::go_to_line::Toggle, window, cx| {
                reveal_text(editor, window, cx)
            }),
        );
    let root = layout_actions(root, cx);
    let fade = arriving(editor, window)
        .filter(|(from, _)| *from == MarkdownLayout::Editor)
        .map(|(_, value)| value);
    root.child(
        div()
            .flex_1()
            .min_w_0()
            .size_full()
            .flex()
            .when_some(fade, |pane, value| pane.opacity(value))
            .child(render_preview(editor, false, window, cx)),
    )
    .children(floating_switch(editor, cx))
    .into_any_element()
}

/// The text area and the preview side by side (Editor and Preview), or the text area alone with the
/// toolbar over it (Editor Only).
pub fn render_with_text(
    editor: &mut Editor,
    text_area: AnyElement,
    layout: MarkdownLayout,
    window: &mut Window,
    cx: &mut Context<Editor>,
) -> AnyElement {
    let ui = Theme::ui(cx);
    // The pane that came with a switch fades in: the preview from Editor Only, the text from
    // Preview Only (the other one was there and only widens or narrows).
    let arriving = match layout {
        MarkdownLayout::Split => arriving(editor, window),
        _ => None,
    };
    let fade = |pane: MarkdownLayout| {
        arriving
            .filter(|(from, _)| *from == pane)
            .map(|(_, value)| value)
    };
    let content = match layout {
        MarkdownLayout::Split => div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_row()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .when_some(fade(MarkdownLayout::Preview), |pane, value| {
                        pane.opacity(value)
                    })
                    .child(text_area),
            )
            .child(div().flex_none().w(px(1.)).bg(ui.divider))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .when_some(fade(MarkdownLayout::Editor), |pane, value| {
                        pane.opacity(value)
                    })
                    .child(render_preview(editor, true, window, cx)),
            )
            .into_any_element(),
        _ => text_area,
    };
    div()
        .flex_1()
        .min_h_0()
        .relative()
        .flex()
        .flex_col()
        .child(content)
        .children(floating_switch(editor, cx))
        .into_any_element()
}

/// The layouts' switch over the top right of the text and the preview.
fn floating_switch(editor: &Editor, cx: &mut Context<Editor>) -> Option<Div> {
    let switch = layout_switch(editor, cx.weak_entity(), cx)?;
    Some(
        div()
            .absolute()
            .top(px(8.))
            .right(px(14.))
            .rounded(px(RADIUS_SM + 2.))
            .bg(Theme::ui(cx).editor)
            .child(switch),
    )
}

/// The preview: a list of the document's blocks in a readable column. In Editor and Preview
/// (`follow`), it keeps the block at the editor's top line at its top.
fn render_preview(
    editor: &mut Editor,
    follow: bool,
    window: &mut Window,
    cx: &mut Context<Editor>,
) -> AnyElement {
    let ui = Theme::ui(cx);
    if let Some(state) = &mut editor.markdown {
        advance_glide(state, window);
    }
    let dir = editor
        .document
        .path()
        .and_then(Path::parent)
        .map(Path::to_path_buf);
    let Some(state) = &editor.markdown else {
        return div().into_any_element();
    };
    let ctx = Rc::new(Ctx {
        doc: state.doc.clone(),
        dir,
        width: state.width.clone(),
        list: state.list.clone(),
        anchors: anchors(&state.doc),
        editor: cx.entity().downgrade(),
        pictures: state.pictures.clone(),
        tables: state.tables.clone(),
    });
    // Before the list lays its items out: the column's width for the pictures and, following the
    // editor, the scroll — after the text's element has scrolled in this very frame.
    let sync = {
        let ctx = ctx.clone();
        let synced = state.synced.clone();
        canvas(
            move |bounds, _, cx| {
                ctx.width.set(f32::from(bounds.size.width));
                if follow {
                    follow_editor(&ctx, &synced, cx);
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .size_full()
    };
    let items = {
        let ctx = ctx.clone();
        list(state.list.clone(), move |index, window, cx| {
            render_item(&ctx, index, window, cx)
        })
    };
    let empty = state.doc.blocks.is_empty().then(|| {
        div()
            .absolute()
            .top(px(INSET_TOP))
            .left(px(INSET_X))
            .text_color(ui.text_muted)
            .child(tr("The document is empty"))
    });
    div()
        .flex_1()
        .min_w_0()
        .size_full()
        .relative()
        .font_family(theme::ui_font())
        .text_size(px(TEXT_SIZE))
        .line_height(px(TEXT_LINE))
        .text_color(ui.foreground)
        .child(sync)
        .child(items.size_full())
        .children(empty)
        .into_any_element()
}

/// Scrolls the preview to the block at the editor's top line, once it is another line than `synced`.
fn follow_editor(ctx: &Ctx, synced: &Cell<Option<f32>>, cx: &App) {
    let Some(editor) = ctx.editor.upgrade() else {
        return;
    };
    let editor = editor.read(cx);
    let line_height = editor
        .layout
        .as_ref()
        .map_or(theme::line_height(), |layout| f32::from(layout.line_height));
    // The display row at the top, and the line it is in with how far into it (soft wraps, part
    // 10.5: a line may take several rows).
    let top_row = editor.scroll.y.max(0.) / line_height;
    let wrap = &editor.wrap;
    let line = wrap.row_to_line(top_row as usize);
    let into = (top_row - wrap.line_to_row(line) as f32) / wrap.line_rows(line) as f32;
    let top = line as f32 + into.clamp(0., 0.999);
    if synced.get().is_some_and(|last| (last - top).abs() < 0.001) {
        return;
    }
    synced.set(Some(top));
    let visible = editor
        .layout
        .as_ref()
        .map_or(0, |layout| layout.visible_lines());
    // The editor shows the end of the text: so does the preview.
    if top_row > 0. && top_row as usize + visible >= wrap.row_count() {
        ctx.list.scroll_to(ListOffset {
            item_ix: ctx.doc.blocks.len(),
            offset_in_item: px(0.),
        });
        return;
    }
    if let Some((index, into)) = block_at_line(&ctx.doc.blocks, top) {
        let height = ctx
            .list
            .bounds_for_item(index)
            .map_or(px(0.), |bounds| bounds.size.height);
        ctx.list.scroll_to(ListOffset {
            item_ix: index,
            offset_in_item: height * into,
        });
    }
}
