//! The switch of a Markdown file's layouts: its text, the text and the preview, the preview.

use gpui::prelude::*;
use gpui::{Action, App, Div, WeakEntity, div, px};

use crate::Editor;
use crate::ui::markdown_preview::{EditorAndPreview, EditorOnly, PreviewOnly, set_layout};
use flux_base::components as ui;
use flux_base::i18n::tr;
use flux_base::icons::{IconName, icon};
use flux_base::settings::MarkdownLayout;
use flux_base::theme::Theme;

const LAYOUTS: [MarkdownLayout; 3] = [
    MarkdownLayout::Editor,
    MarkdownLayout::Split,
    MarkdownLayout::Preview,
];

/// The switch for `editor` (`this` — its own handle), once its file is known to be Markdown.
pub fn layout_switch(editor: &Editor, this: WeakEntity<Editor>, cx: &App) -> Option<Div> {
    let state = editor.markdown.as_ref()?;
    let ui = Theme::ui(cx);
    let chosen = LAYOUTS
        .iter()
        .position(|layout| *layout == state.layout)
        .unwrap_or(0);
    let parts = LAYOUTS.map(|layout| {
        let (name, label, action): (_, _, Box<dyn Action>) = match layout {
            MarkdownLayout::Editor => (
                IconName::LayoutEditor,
                tr("Editor Only"),
                Box::new(EditorOnly),
            ),
            MarkdownLayout::Split => (
                IconName::LayoutSplit,
                tr("Editor and Preview"),
                Box::new(EditorAndPreview),
            ),
            MarkdownLayout::Preview => (
                IconName::LayoutPreview,
                tr("Preview Only"),
                Box::new(PreviewOnly),
            ),
        };
        let color = if layout == state.layout {
            ui.foreground
        } else {
            ui.text_muted
        };
        div()
            .id(label)
            .group(label)
            .w(px(28.))
            .h_full()
            .flex()
            .items_center()
            .justify_center()
            .tooltip(ui::tooltip(label, ui::shortcut_for(action.as_ref(), cx)))
            .child(
                icon(name, color)
                    .size(px(15.))
                    .group_hover(label, move |icon| icon.text_color(ui.foreground)),
            )
            .into_any_element()
    });
    let choose = move |index: usize, window: &mut gpui::Window, cx: &mut App| {
        this.update(cx, |editor, cx| {
            set_layout(editor, LAYOUTS[index], window, cx)
        })
        .ok();
    };
    Some(
        state
            .segments
            .control("markdown-layout", chosen, 22., parts, choose, ui)
            .p(px(1.)),
    )
}
