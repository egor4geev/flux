//! What the file in sight can be seen as: the switch at the end of the line with its path.

use std::path::PathBuf;

use gpui::prelude::*;
use gpui::{AnyElement, App, Context, Window, px};

use crate::base::components as ui;
use crate::base::icons::IconName;
use crate::base::theme::Theme;
use crate::editor::markdown_preview::layout_switch;
use crate::i18n::tr;
use crate::media::image_view::{ImageSource, ShowPreview, ShowText, is_svg};
use crate::workspace::areas::TabArea;
use crate::workspace::{TabItem, Workspace};

impl Workspace {
    /// The layouts of a Markdown file, the text and the picture of an SVG: these are two tabs.
    pub(in crate::workspace) fn view_switch(
        &self,
        area: TabArea,
        item: &TabItem,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if let TabItem::Editor(editor) = item
            && let Some(switch) = editor.update(cx, layout_switch)
        {
            return Some(switch);
        }
        let (path, picture) = match item {
            TabItem::Editor(editor) => (editor.read(cx).document().path()?, false),
            TabItem::Image(view) => (view.read(cx).path()?, true),
            _ => return None,
        };
        let path = Some(path).filter(|path| is_svg(path))?.to_path_buf();
        Some(self.svg_switch(area, path, picture, cx))
    }

    fn svg_switch(
        &self,
        area: TabArea,
        path: PathBuf,
        picture: bool,
        cx: &Context<Self>,
    ) -> AnyElement {
        let ui = Theme::ui(cx);
        let parts = [
            ui::icon_segment(
                IconName::LayoutEditor,
                tr("Text"),
                &ShowText,
                !picture,
                ui,
                cx,
            ),
            ui::icon_segment(
                IconName::LayoutPreview,
                tr("Preview"),
                &ShowPreview,
                picture,
                ui,
                cx,
            ),
        ];
        let this = cx.weak_entity();
        let choose = move |index: usize, window: &mut Window, cx: &mut App| {
            this.update(cx, |this, cx| match index {
                0 => this.open_text(path.clone(), window, cx),
                _ => this.open_image(ImageSource::File(path.clone()), true, window, cx),
            })
            .ok();
        };
        let segments = &self.tab_strip.of(area).views;
        segments
            .control("svg-view", usize::from(picture), 22., parts, choose, ui)
            .p(px(1.))
            .into_any_element()
    }
}
