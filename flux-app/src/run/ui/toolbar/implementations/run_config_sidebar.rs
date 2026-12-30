//! The list of the window with the configurations.

use flux_run::{RunConfig, RunLanguage};
use gpui::prelude::*;
use gpui::{AnyElement, Context, Div, FontWeight, Stateful, div, px};

use crate::base::components::{self as ui, RADIUS_SM};
use crate::base::icons::{IconName, icon};
use crate::base::motion;
use crate::base::sheet;
use crate::base::theme::{self, UiColors};
use crate::i18n::tr;
use crate::run::model::toolbar::{ConfigBook, EditingTarget};
use crate::run::ui::toolbar::implementations::language_icon::language_icon;
use crate::run::ui::toolbar::structs::run_config_modal::RunConfigModal;

const SIDEBAR_WIDTH: f32 = 210.;

/// The mark of a configuration with changes to save.
const DOT: f32 = 6.;

impl RunConfigModal {
    pub(in crate::run::ui::toolbar) fn render_sidebar(
        &self,
        compact: bool,
        ui: UiColors,
        cx: &Context<Self>,
    ) -> Div {
        let row_height = if compact { 24. } else { 28. };
        let add_btn = (!compact).then(|| {
            sheet::stop(div().id("run-modal-add"), ui)
                .w_full()
                .flex_none()
                .h(px(row_height))
                .px_2p5()
                .flex()
                .items_center()
                .justify_center()
                .gap_1p5()
                .rounded(px(RADIUS_SM))
                .bg(ui.accent_soft)
                .text_size(px(theme::TEXT_SM))
                .font_weight(FontWeight::MEDIUM)
                .text_color(ui.accent_text)
                .cursor_pointer()
                .hover(move |style| style.bg(ui.list_selected))
                .active(motion::press)
                .on_click(cx.listener(|this, _, window, cx| this.start_new_draft(window, cx)))
                .child(icon(IconName::Plus, ui.accent_text).size(px(13.)))
                .child(tr("New configuration"))
        });
        let book = self.book.as_ref();
        div()
            .flex_none()
            .when(compact, |side| {
                side.w_full().h(px(108.)).p_1().gap(px(2.)).border_b_1()
            })
            .when(!compact, |side| {
                side.w(px(SIDEBAR_WIDTH))
                    .h_full()
                    .p_3()
                    .gap_1p5()
                    .border_r_1()
            })
            .flex()
            .flex_col()
            .border_color(ui.divider)
            .children(add_btn)
            .children(book.map(|book| self.render_sidebar_list(book, compact, row_height, ui, cx)))
    }

    /// [`Self::row_in_list`] counts these children.
    fn render_sidebar_list(
        &self,
        book: &ConfigBook,
        compact: bool,
        row_height: f32,
        ui: UiColors,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let label_pt = if compact { px(2.) } else { px(8.) };
        let group = |label: &'static str, rows: Vec<AnyElement>| {
            let label = div()
                .pt(label_pt)
                .px_1()
                .child(ui::section_label(label, ui))
                .into_any_element();
            let named = !rows.is_empty();
            named.then_some(label).into_iter().chain(rows)
        };
        let row = |(target, config): (EditingTarget, &RunConfig)| {
            self.render_sidebar_item(book, target, config.language, row_height, ui, cx)
        };
        div()
            .id("run-modal-sidebar-list")
            .w_full()
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.sidebar_scroll)
            .flex()
            .flex_col()
            .gap(px(if compact { 2. } else { 6. }))
            .children(book.drafts().map(row))
            .children(group(tr("Project"), book.saved().map(row).collect()))
            .children(group(tr("Auto-detected"), book.found().map(row).collect()))
    }

    fn render_sidebar_item(
        &self,
        book: &ConfigBook,
        target: EditingTarget,
        language: RunLanguage,
        row_height: f32,
        ui: UiColors,
        cx: &Context<Self>,
    ) -> AnyElement {
        let (glyph, color) = language_icon(language, ui);
        let selected = book.current() == target;
        let id = match target {
            EditingTarget::NewDraft(index) => ("new", index),
            EditingTarget::SavedProject(index) => ("proj", index),
            EditingTarget::AutoCopy(index) => ("auto", index),
        };
        let changed = book
            .is_changed(target)
            .then(|| div().flex_none().size(px(DOT)).rounded_full().bg(ui.accent));
        sheet::stop(div().id(id), ui)
            .w_full()
            .flex_none()
            .h(px(row_height))
            .px_2()
            .flex()
            .items_center()
            .gap_1p5()
            .rounded(px(RADIUS_SM))
            .bg(if selected {
                ui.list_selected
            } else {
                gpui::transparent_black()
            })
            .text_size(px(theme::TEXT_SM))
            .text_color(if selected {
                ui.foreground
            } else {
                ui.text_soft
            })
            .cursor_pointer()
            .hover(move |style| style.bg(if selected { ui.list_selected } else { ui.hover }))
            .on_click(
                cx.listener(move |this, _, window, cx| this.select_target(target, window, cx)),
            )
            .child(icon(glyph, color).size(px(13.)))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .child(book.name(target).to_string()),
            )
            .children(changed)
            .into_any_element()
    }
}
