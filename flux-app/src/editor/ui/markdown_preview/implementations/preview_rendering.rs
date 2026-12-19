//! Drawing the preview alone or beside the text, and its toolbar.

use std::path::Path;
use std::rc::Rc;

use gpui::prelude::*;
use gpui::{AnyElement, Context, ElementId, ListOffset, Window, canvas, div, list, px};

use crate::base::components::{self as ui, RADIUS_MD};
use crate::base::icons::IconName;
use crate::base::settings::MarkdownLayout;
use crate::base::theme::{self, Theme};
use crate::editor::Editor;
use crate::editor::model::markdown_preview::{anchors, block_at_line};
use crate::editor::ui::markdown_preview::{
    CONTEXT, Ctx, EditorAndPreview, EditorOnly, PreviewOnly, SCROLL_STEP, ScrollDown, ScrollHow,
    ScrollPageDown, ScrollPageUp, ScrollToBottom, ScrollToTop, ScrollUp, TEXT_LINE, TEXT_SIZE,
    advance_glide, arriving, layout_actions, render_item, reveal_text, scroll, set_layout,
};
use crate::i18n::tr;

/// The readable column of the preview, as the chat's; the side and top insets around it.
pub(in crate::editor::ui::markdown_preview) const COLUMN_MAX_WIDTH: f32 = 780.;

pub(in crate::editor::ui::markdown_preview) const INSET_X: f32 = 32.;

pub(in crate::editor::ui::markdown_preview) const INSET_TOP: f32 = 28.;

pub(in crate::editor::ui::markdown_preview) const INSET_BOTTOM: f32 = 64.;

/// The editor in Preview Only: the preview takes the whole area, the keys scroll it, ⌘S saves.
pub(crate) fn render_preview_only(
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
        .on_action(cx.listener(|editor, _: &crate::editor::Save, _, cx| editor.save(cx).detach()))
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
            cx.listener(|editor, _: &crate::base::find_bar::Deploy, window, cx| {
                reveal_text(editor, window, cx)
            }),
        )
        .on_action(cx.listener(
            |editor, _: &crate::base::find_bar::DeployReplace, window, cx| {
                reveal_text(editor, window, cx)
            },
        ))
        .on_action(cx.listener(
            |editor, _: &crate::editor::go_to_line::Toggle, window, cx| {
                reveal_text(editor, window, cx)
            },
        ));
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
    .child(render_toolbar(MarkdownLayout::Preview, cx))
    .into_any_element()
}

/// The text area and the preview side by side (Editor and Preview), or the text area alone with the
/// toolbar over it (Editor Only).
pub(crate) fn render_with_text(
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
            .child(div().flex_none().w(px(1.)).my_1().bg(ui.divider))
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
        .child(render_toolbar(layout, cx))
        .into_any_element()
}

/// The three layout buttons at the top right of the editor, as in JetBrains IDEs.
fn render_toolbar(layout: MarkdownLayout, cx: &mut Context<Editor>) -> impl IntoElement + use<> {
    let ui = Theme::ui(cx);
    let buttons = [
        (
            MarkdownLayout::Editor,
            IconName::LayoutEditor,
            "Editor Only",
        ),
        (
            MarkdownLayout::Split,
            IconName::LayoutSplit,
            "Editor and Preview",
        ),
        (
            MarkdownLayout::Preview,
            IconName::LayoutPreview,
            "Preview Only",
        ),
    ];
    // Over the text and the preview's content: quieter until the mouse comes to it.
    div()
        .id("markdown-layouts")
        .absolute()
        .top(px(6.))
        .right(px(14.))
        .flex()
        .gap(px(2.))
        .p(px(2.))
        .rounded(px(RADIUS_MD))
        .bg(ui.island)
        .border_1()
        .border_color(ui.divider)
        .opacity(0.72)
        .hover(|toolbar| toolbar.opacity(1.))
        .children(
            buttons
                .into_iter()
                .enumerate()
                .map(|(index, (choice, name, label))| {
                    let action: Box<dyn gpui::Action> = match choice {
                        MarkdownLayout::Editor => Box::new(EditorOnly),
                        MarkdownLayout::Split => Box::new(EditorAndPreview),
                        MarkdownLayout::Preview => Box::new(PreviewOnly),
                    };
                    ui::toggle_button(
                        ElementId::NamedInteger("markdown-layout".into(), index as u64),
                        name,
                        layout == choice,
                        ui,
                    )
                    .tooltip(ui::tooltip(
                        tr(label),
                        ui::shortcut_for(action.as_ref(), cx),
                    ))
                    .on_click(cx.listener(move |editor, _, window, cx| {
                        set_layout(editor, choice, window, cx)
                    }))
                }),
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
    });
    // Before the list lays its items out: the column's width for the pictures and, following the
    // editor, the scroll — after the text's element has scrolled in this very frame.
    let sync = {
        let ctx = ctx.clone();
        let synced = state.synced.clone();
        canvas(
            move |bounds, _, cx| {
                ctx.width.set(f32::from(bounds.size.width));
                if !follow {
                    return;
                }
                let Some(editor) = ctx.editor.upgrade() else {
                    return;
                };
                let editor = editor.read(cx);
                let line_height = editor
                    .layout
                    .as_ref()
                    .map_or(theme::LINE_HEIGHT, |layout| f32::from(layout.line_height));
                // The display row at the top, and the line it is in with how far into it (soft
                // wraps, part 10.5: a line may take several rows).
                let top_row = editor.scroll.y.max(0.) / line_height;
                let wrap = &editor.wrap;
                let line = wrap.row_to_line(top_row as usize);
                let into = (top_row - wrap.line_to_row(line) as f32) / wrap.line_rows(line) as f32;
                let top = line as f32 + into.clamp(0., 0.999);
                if synced.get().is_some_and(|last| (last - top).abs() < 0.001) {
                    return;
                }
                synced.set(Some(top));
                let rows = wrap.row_count();
                let visible = editor
                    .layout
                    .as_ref()
                    .map_or(0, |layout| layout.visible_lines());
                // The editor shows the end of the text: so does the preview.
                if top_row > 0. && top_row as usize + visible >= rows {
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
            },
            |_, _, _, _| {},
        )
        .absolute()
        .size_full()
    };
    let items = {
        let ctx = ctx.clone();
        list(state.list.clone(), move |index, _, cx| {
            render_item(&ctx, index, cx)
        })
    };
    div()
        .flex_1()
        .min_w_0()
        .size_full()
        .relative()
        .bg(ui.island)
        .font_family(theme::UI_FONT)
        .text_size(px(TEXT_SIZE))
        .line_height(px(TEXT_LINE))
        .text_color(ui.foreground)
        .child(sync)
        .child(items.size_full())
        .into_any_element()
}
