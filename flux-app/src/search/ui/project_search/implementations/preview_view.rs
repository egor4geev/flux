use std::path::{Path, PathBuf};

use gpui::prelude::*;
use gpui::{AnyElement, ClickEvent, Context, Div, FontWeight, SharedString, div, px, relative};

use crate::base::components as ui;
use crate::base::icons::{IconName, file_icon};
use crate::base::theme::{self, Theme};
use crate::i18n::{tr, trf};
use crate::search::model::project_search::{
    PreviewPlace, Row, match_ordinal, selected_match, split_path,
};
use crate::search::ui::project_search::{OpenMatch, ProjectSearch};

/// The share of the results' place given to the preview under them, and beside them.
const PREVIEW_HEIGHT: f32 = 0.48;

const PREVIEW_WIDTH: f32 = 0.52;

const PREVIEW_HEADER_HEIGHT: f32 = 34.;

impl ProjectSearch {
    /// Preview below the list: a header (file, line, match number) and a read-only editor.
    pub(in crate::search::ui::project_search) fn render_preview(
        &self,
        place: PreviewPlace,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if self.preview.is_empty() {
            return None;
        }
        let ui = Theme::ui(cx);
        let selected = selected_match(&self.rows, self.selected);
        let named = match self.selected_row() {
            Some(Row::NamedFile(hit)) => Some(PathBuf::from(&*self.named.hits[hit].path)),
            _ => None,
        };
        let path = match (selected, named, &self.preview.shown) {
            (Some((file, _)), _, _) => self.results[file].path.clone(),
            (None, Some(named), _) => named,
            (None, None, Some((path, _))) => path.clone(),
            (None, None, None) => self.preview.loading.clone().unwrap_or_default(),
        };
        let message = |text: SharedString, color| {
            div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(theme::TEXT_SM))
                .text_color(color)
                .child(text)
                .into_any_element()
        };
        let body = match (&self.preview.message, &self.preview.shown) {
            (Some((failed, text)), _) if *failed == path => message(text.clone(), ui.text_muted),
            (_, Some((shown, editor))) => div()
                .size_full()
                // While another file is being read, the previous one is shown dimmed.
                .when(*shown != path, |body| body.opacity(0.45))
                .child(editor.clone())
                .into_any_element(),
            _ => message(tr("Loading…").into(), ui.dim),
        };
        let header = self.render_preview_header(&path, selected, cx);
        Some(
            div()
                .flex_none()
                .map(|pane| match place {
                    PreviewPlace::Beside => pane.h_full().w(relative(PREVIEW_WIDTH)).border_l_1(),
                    _ => pane.h(relative(PREVIEW_HEIGHT)).border_t_1(),
                })
                .flex()
                .flex_col()
                .border_color(ui.divider)
                .bg(ui.editor)
                .child(header)
                .child(
                    div()
                        .id("preview")
                        .flex_1()
                        .min_h_0()
                        .pt_0p5()
                        .pb_1()
                        // Double-clicking the preview opens the match in the editor.
                        .on_click(cx.listener(|this, event: &ClickEvent, _, cx| {
                            if event.click_count() >= 2 {
                                this.open_selected(cx);
                            }
                        }))
                        .child(body),
                )
                .into_any_element(),
        )
    }

    /// The header: the file, the line, which match of all it is, and a button to the editor.
    fn render_preview_header(
        &self,
        path: &Path,
        selected: Option<(usize, usize)>,
        cx: &mut Context<Self>,
    ) -> Div {
        let ui = Theme::ui(cx);
        let (name, dir) = split_path(path);
        let line = selected.map(|(file, line)| self.results[file].lines[line].line + 1);
        let ordinal = selected.map(|(file, line)| match_ordinal(&self.results, file, line));
        div()
            .flex_none()
            .h(px(PREVIEW_HEADER_HEIGHT))
            .pl_4()
            .pr_2()
            .flex()
            .items_center()
            .gap_2()
            .whitespace_nowrap()
            .text_size(px(theme::TEXT_SM))
            .child(file_icon(&name, &ui).render().size(px(14.)))
            .child(
                // The path on one line: the directory is dimmed, the name is brighter, the line
                // number is in the accent color.
                div()
                    .min_w_0()
                    .flex()
                    .overflow_hidden()
                    .when(!dir.is_empty(), |path| {
                        path.child(
                            div()
                                .min_w_0()
                                .truncate()
                                .text_color(ui.dim)
                                .child(format!("{dir}/")),
                        )
                    })
                    .child(
                        div()
                            .flex_none()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(ui.foreground)
                            .child(name),
                    )
                    .children(line.map(|line| {
                        div()
                            .flex_none()
                            .text_color(ui.accent_text)
                            .child(format!(":{line}"))
                    })),
            )
            .child(div().flex_1())
            .children(ordinal.map(|ordinal| {
                div()
                    .flex_none()
                    .text_color(ui.dim)
                    .child(trf("{0} of {1}", &[&ordinal, &self.found.0]))
            }))
            .child(
                ui::icon_button("open-in-editor", IconName::ArrowUpRight, ui)
                    .tooltip(ui::tooltip(
                        tr("Open in Editor"),
                        ui::shortcut_for(&OpenMatch, cx),
                    ))
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.open_selected(cx))),
            )
    }
}
