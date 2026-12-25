use gpui::prelude::*;
use gpui::{AnyElement, ClickEvent, Context, Div, FontWeight, div, px};

use crate::base::components as ui;
use crate::base::icons::{IconName, icon};
use crate::base::theme::{self, Theme, UiColors};
use crate::i18n::{tr, trn};
use crate::search::model::project_search::{Status, status_text};
use crate::search::ui::project_search::{
    ProjectSearch, ToggleCaseSensitive, ToggleRegex, ToggleWholeWord, pulse,
};

const HEADER_HEIGHT: f32 = 42.;

const QUERY_HEIGHT: f32 = 42.;

/// The width of the file mask; in a narrow window it leaves more to the query.
const MASK_WIDTH: f32 = 190.;

const NARROW_MASK_WIDTH: f32 = 116.;

/// A window narrower than this is narrow.
pub(in crate::search::ui::project_search) const NARROW: f32 = 640.;

impl ProjectSearch {
    /// The title, how the search goes, and ×.
    pub(in crate::search::ui::project_search) fn render_header(
        &self,
        cx: &mut Context<Self>,
    ) -> Div {
        let ui = Theme::ui(cx);
        let close = ui::icon_button("close", IconName::Close, ui)
            .tooltip(ui::tooltip(tr("Close"), Some("Esc".into())))
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.close(cx)));
        div()
            .flex_none()
            .h(px(HEADER_HEIGHT))
            .pl_4()
            .pr_2()
            .flex()
            .items_center()
            .gap(px(10.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(tr("Find in Files")),
            )
            .child(self.render_status(ui))
            .child(close)
    }

    /// The query with its switches, and the file mask. A query or a mask that can't be read has a
    /// red line under it.
    pub(in crate::search::ui::project_search) fn render_query(
        &self,
        width: f32,
        cx: &mut Context<Self>,
    ) -> Div {
        let ui = Theme::ui(cx);
        let toggle = |id: &'static str,
                      name: IconName,
                      on: bool,
                      label: &'static str,
                      action: &dyn gpui::Action,
                      option: fn(&mut ProjectSearch) -> &mut bool,
                      cx: &mut Context<Self>| {
            ui::toggle_button(id, name, on, ui)
                .tooltip(ui::tooltip(label, ui::shortcut_for(action, cx)))
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    this.toggle_option(option, window, cx)
                }))
        };
        let failed = matches!(self.status, Status::Error(_) | Status::BadMask(_));
        let mask_width = match width < NARROW {
            true => NARROW_MASK_WIDTH,
            false => MASK_WIDTH,
        };
        div()
            .flex_none()
            .h(px(QUERY_HEIGHT))
            .pl_4()
            .pr_3()
            .flex()
            .items_center()
            .gap_1()
            .border_b_1()
            .border_color(if failed { ui.error } else { ui.divider })
            .child(icon(IconName::Search, ui.text_muted).size(px(16.)))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .ml(px(6.))
                    .mr_1()
                    .child(self.query.clone()),
            )
            .child(toggle(
                "case",
                IconName::CaseSensitive,
                self.case_sensitive,
                tr("Match Case"),
                &ToggleCaseSensitive,
                |this| &mut this.case_sensitive,
                cx,
            ))
            .child(toggle(
                "word",
                IconName::WholeWord,
                self.whole_word,
                tr("Words"),
                &ToggleWholeWord,
                |this| &mut this.whole_word,
                cx,
            ))
            .child(toggle(
                "regex",
                IconName::Regex,
                self.regex,
                tr("Regex"),
                &ToggleRegex,
                |this| &mut this.regex,
                cx,
            ))
            .child(div().w(px(1.)).h(px(18.)).mx_2().bg(ui.divider))
            .child(
                div()
                    .flex_none()
                    .w(px(mask_width))
                    .flex()
                    .items_center()
                    .gap_1p5()
                    .child(icon(IconName::Filter, ui.text_muted).size(px(14.)))
                    .child(div().flex_1().min_w_0().child(self.mask.clone())),
            )
    }

    /// Status in the header: search in progress, how many matches were found, only the first ones
    /// shown. Errors and "no results" are shown large in place of the list.
    fn render_status(&self, ui: UiColors) -> AnyElement {
        let row = div()
            .flex_none()
            .flex()
            .items_center()
            .gap_1p5()
            .whitespace_nowrap()
            .text_size(px(theme::TEXT_SM))
            .text_color(ui.text_muted);
        match &self.status {
            Status::Searching => row
                .child(pulse(ui))
                .child(status_text(&self.status, self.found).0),
            Status::Done(summary) if summary.truncated => row
                .text_color(ui.warning)
                .child(icon(IconName::Warning, ui.warning).size(px(14.)))
                .child(status_text(&self.status, self.found).0),
            Status::Done(summary) if summary.matches > 0 => row
                .gap_1()
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(ui.foreground)
                        .child(trn(summary.matches, "{n} result", "{n} results")),
                )
                .child(trn(summary.files_matched, "in {n} file", "in {n} files")),
            _ => row,
        }
        .into_any_element()
    }
}
