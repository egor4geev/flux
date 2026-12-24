//! The switch of a Markdown file's layouts: its text, the text and the preview, the preview.

use gpui::prelude::*;
use gpui::{Action, AnyElement, App, Context, Window, px};

use crate::Editor;
use crate::ui::markdown_preview::{EditorAndPreview, EditorOnly, PreviewOnly, layout, set_layout};
use flux_base::components as ui;
use flux_base::i18n::tr;
use flux_base::icons::IconName;
use flux_base::settings::MarkdownLayout;
use flux_base::theme::Theme;

const LAYOUTS: [MarkdownLayout; 3] = [
    MarkdownLayout::Editor,
    MarkdownLayout::Split,
    MarkdownLayout::Preview,
];

/// The switch for the tab of `editor`, if its file is Markdown: it goes to the end of the line with
/// the file's path.
pub fn layout_switch(editor: &mut Editor, cx: &mut Context<Editor>) -> Option<AnyElement> {
    let current = editor.in_view(None, |editor| layout(editor, cx))?;
    let ui = Theme::ui(cx);
    let parts = LAYOUTS.map(|layout| {
        let (name, label, action): (_, _, &dyn Action) = match layout {
            MarkdownLayout::Editor => (IconName::LayoutEditor, tr("Editor Only"), &EditorOnly),
            MarkdownLayout::Split => (
                IconName::LayoutSplit,
                tr("Editor and Preview"),
                &EditorAndPreview,
            ),
            MarkdownLayout::Preview => (IconName::LayoutPreview, tr("Preview Only"), &PreviewOnly),
        };
        ui::icon_segment(name, label, action, layout == current, ui, cx)
    });
    let chosen = LAYOUTS.iter().position(|layout| *layout == current);
    let this = cx.weak_entity();
    let choose = move |index: usize, window: &mut Window, cx: &mut App| {
        this.update(cx, |editor, cx| {
            // A diff of the file beside it may have the keyboard.
            editor.come_forward(None, cx);
            set_layout(editor, LAYOUTS[index], window, cx)
        })
        .ok();
    };
    let segments = &editor.markdown.as_ref()?.segments;
    Some(
        segments
            .control(
                "markdown-layout",
                chosen.unwrap_or(0),
                22.,
                parts,
                choose,
                ui,
            )
            .p(px(1.))
            .into_any_element(),
    )
}
