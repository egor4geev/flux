use flux_run::{RunConfig, RunKind};
use gpui::prelude::*;
use gpui::{
    AnyElement, Context, DismissEvent, Div, FontWeight, MouseButton, Render, Stateful, Window, div,
    px,
};

use crate::base::components::{self as ui, RADIUS_SM, RADIUS_XS};
use crate::base::icons::{IconName, icon};
use crate::base::motion;
use crate::base::sheet;
use crate::base::theme::{self, Theme, UiColors};
use crate::i18n::tr;
use crate::run::actions::ModalDismiss;
use crate::run::model::toolbar::EditingTarget;
use crate::run::ui::toolbar::implementations::language_icon::language_icon;
use crate::run::ui::toolbar::structs::run_config_modal::RunConfigModal;

const MODAL_WIDTH: f32 = 720.;
const MODAL_HEIGHT: f32 = 510.;

const SIDEBAR_WIDTH: f32 = 210.;

impl RunConfigModal {
    fn render_header(&self, compact: bool, ui: UiColors, cx: &Context<Self>) -> Div {
        let badge = div()
            .flex_none()
            .h(px(20.))
            .px_2()
            .flex()
            .items_center()
            .rounded(px(RADIUS_XS))
            .bg(ui.hover)
            .border_1()
            .border_color(ui.divider)
            .font_family(theme::code_font())
            .text_size(px(theme::TEXT_XS))
            .text_color(ui.text_muted)
            .child(flux_run::RUN_CONFIG_REL_PATH);
        let add_compact = compact.then(|| {
            ui::icon_button("run-modal-add", IconName::Plus, ui)
                .flex_none()
                .tooltip(ui::tooltip(tr("New configuration"), None))
                .on_click(cx.listener(|this, _, window, cx| this.start_new_draft(window, cx)))
        });
        let close = ui::icon_button("run-modal-close", IconName::Close, ui)
            .flex_none()
            .tooltip(ui::tooltip(tr("Close"), Some("⎋".into())))
            .on_click(cx.listener(|_, _, _, cx| cx.emit(DismissEvent)));
        div()
            .flex_none()
            .w_full()
            .h(px(if compact { 36. } else { 52. }))
            .px(px(if compact { 8. } else { 20. }))
            .flex()
            .items_center()
            .gap_2()
            .border_b_1()
            .border_color(ui.divider)
            .child(icon(IconName::Play, ui.accent).size(px(sheet::MARK)))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(px(theme::TEXT_LG))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(ui.foreground)
                    .child(tr("Run Configurations")),
            )
            .when(!compact, |header| header.child(badge))
            .children(add_compact)
            .child(close)
    }

    fn render_sidebar(&self, compact: bool, ui: UiColors, cx: &Context<Self>) -> Div {
        let row_height = if compact { 24. } else { 28. };
        let add_btn = (!compact).then(|| {
            div()
                .id("run-modal-add")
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
        let list = self.render_sidebar_list(compact, row_height, ui, cx);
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
            .child(list)
    }

    fn render_sidebar_list(
        &self,
        compact: bool,
        row_height: f32,
        ui: UiColors,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let label_pt = if compact { px(2.) } else { px(8.) };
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
            .when(matches!(self.editing, EditingTarget::NewDraft), |side| {
                side.child(self.render_draft_item(row_height, ui))
            })
            .when(!self.saved_project.is_empty(), |side| {
                side.child(
                    div()
                        .pt(label_pt)
                        .px_1()
                        .child(ui::section_label(tr("Project"), ui)),
                )
                .children(self.saved_project.iter().enumerate().map(|(i, cfg)| {
                    self.render_sidebar_item(
                        "proj",
                        i,
                        EditingTarget::SavedProject(i),
                        cfg,
                        row_height,
                        ui,
                        cx,
                    )
                }))
            })
            .when(!self.auto_configs.is_empty(), |side| {
                side.child(
                    div()
                        .pt(label_pt)
                        .px_1()
                        .child(ui::section_label(tr("Auto-detected"), ui)),
                )
                .children(self.auto_configs.iter().enumerate().map(|(i, cfg)| {
                    self.render_sidebar_item(
                        "auto",
                        i,
                        EditingTarget::AutoCopy(i),
                        cfg,
                        row_height,
                        ui,
                        cx,
                    )
                }))
            })
    }

    fn render_draft_item(&self, row_height: f32, ui: UiColors) -> AnyElement {
        div()
            .id("run-modal-draft")
            .w_full()
            .flex_none()
            .h(px(row_height))
            .px_2()
            .flex()
            .items_center()
            .gap_1p5()
            .rounded(px(RADIUS_SM))
            .bg(ui.list_selected)
            .text_size(px(theme::TEXT_SM))
            .text_color(ui.foreground)
            .child(icon(IconName::Play, ui.accent).size(px(13.)))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .child(tr("New Run Target")),
            )
            .into_any_element()
    }

    #[allow(clippy::too_many_arguments)]
    fn render_sidebar_item(
        &self,
        group: &'static str,
        index: usize,
        target: EditingTarget,
        cfg: &RunConfig,
        row_height: f32,
        ui: UiColors,
        cx: &Context<Self>,
    ) -> AnyElement {
        let (glyph, color) = language_icon(cfg.language, ui);
        let selected = self.editing == target;
        div()
            .id((group, index))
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
            .on_click(cx.listener(move |this, _, _, cx| this.select_target(target, cx)))
            .child(icon(glyph, color).size(px(13.)))
            .child(div().flex_1().min_w_0().truncate().child(cfg.name.clone()))
            .into_any_element()
    }

    fn render_form(&self, compact: bool, ui: UiColors, cx: &Context<Self>) -> Stateful<Div> {
        let draft = self.draft_config(cx);
        let preview = flux_run::render_single_toml_preview(&draft);
        div()
            .id("run-modal-form")
            .flex_1()
            .min_w_0()
            .min_h_0()
            .when(compact, |form| form.w_full().px_2().py_1())
            .when(!compact, |form| form.h_full().p_4())
            .overflow_y_scroll()
            .track_scroll(&self.form_scroll)
            .flex()
            .flex_col()
            .gap_3()
            .children(
                self.error_message
                    .as_ref()
                    .map(|msg| ui::notice(ui::NoticeKind::Error, msg.clone(), ui)),
            )
            .child(
                div()
                    .w_full()
                    .flex()
                    .flex_none()
                    .when(compact, |row| row.flex_col().gap_1())
                    .when(!compact, |row| row.flex_wrap().items_end().gap_3())
                    .child(
                        div()
                            .when(compact, |name| name.w_full().flex_none())
                            .when(!compact, |name| name.flex_1().min_w(px(180.)))
                            .child(field_block(tr("Name"), self.name_input.clone(), ui)),
                    )
                    .child(self.render_kind_picker(ui, cx)),
            )
            .child(field_block(tr("Command"), self.command_input.clone(), ui))
            .child(
                div()
                    .w_full()
                    .flex()
                    .flex_wrap()
                    .gap_3()
                    .child(div().flex_1().min_w(px(180.)).child(field_block(
                        tr("Working directory"),
                        self.cwd_input.clone(),
                        ui,
                    )))
                    .child(div().flex_1().min_w(px(180.)).child(field_block(
                        tr("Before launch"),
                        self.pre_launch_input.clone(),
                        ui,
                    ))),
            )
            .child(self.render_env_section(ui, cx))
            .child(render_toml_preview(&preview, ui))
    }

    fn render_kind_picker(&self, ui: UiColors, cx: &Context<Self>) -> Div {
        let chosen = match self.editing_kind {
            RunKind::App => 0,
            RunKind::Test => 1,
            RunKind::Script => 2,
        };
        let labels = [tr("App"), tr("Test"), tr("Script")];
        let parts = labels.into_iter().map(|label| {
            div()
                .px_2p5()
                .text_size(px(theme::TEXT_SM))
                .child(label)
                .into_any_element()
        });
        let entity = cx.entity().downgrade();
        let control = self.kind_segments.control(
            "run-kind-segments",
            chosen,
            30.,
            parts,
            move |index, _, cx| {
                let kind = match index {
                    1 => RunKind::Test,
                    2 => RunKind::Script,
                    _ => RunKind::App,
                };
                entity.update(cx, |this, cx| this.set_kind(kind, cx)).ok();
            },
            ui,
        );
        div()
            .flex_none()
            .flex()
            .flex_col()
            .gap_1()
            .child(
                div()
                    .text_size(px(theme::TEXT_SM))
                    .text_color(ui.text_muted)
                    .child(tr("Kind")),
            )
            .child(control)
    }

    fn render_env_section(&self, ui: UiColors, cx: &Context<Self>) -> Div {
        let add = div()
            .id("run-modal-add-env")
            .h(px(22.))
            .px_1p5()
            .flex()
            .items_center()
            .gap_1()
            .rounded(px(RADIUS_XS))
            .cursor_pointer()
            .text_size(px(theme::TEXT_XS))
            .text_color(ui.accent_text)
            .hover(move |style| style.bg(ui.hover))
            .on_click(cx.listener(|this, _, _, cx| this.add_env_row(cx)))
            .child(icon(IconName::Plus, ui.accent_text).size(px(12.)))
            .child(tr("Add"));
        let rows = self.env_rows.iter().enumerate().map(|(idx, row)| {
            div()
                .w_full()
                .flex()
                .items_center()
                .gap_1p5()
                .child(div().w(px(140.)).flex_none().child(row.key.clone()))
                .child(div().flex_1().min_w_0().child(row.value.clone()))
                .child(
                    ui::icon_button(("run-env-del", idx), IconName::Close, ui)
                        .tooltip(ui::tooltip(tr("Remove variable"), None))
                        .on_click(cx.listener(move |this, _, _, cx| this.remove_env_row(idx, cx))),
                )
        });
        div()
            .w_full()
            .flex()
            .flex_col()
            .gap_1p5()
            .child(
                div()
                    .w_full()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(theme::TEXT_SM))
                            .text_color(ui.text_muted)
                            .child(tr("Environment variables")),
                    )
                    .child(add),
            )
            .children(rows)
    }

    fn render_footer(&self, compact: bool, ui: UiColors, cx: &Context<Self>) -> Div {
        let show_delete = self.can_delete();
        let can_save = !self.blocked;
        div()
            .flex_none()
            .w_full()
            .when(compact, |footer| footer.p_1())
            .when(!compact, |footer| footer.px_4().py_3())
            .flex()
            .flex_wrap()
            .items_center()
            .gap_2()
            .border_t_1()
            .border_color(ui.divider)
            .when(show_delete, |foot| {
                foot.child(
                    ui::text_button("run-modal-delete", tr("Delete"), true, ui)
                        .on_click(cx.listener(|this, _, _, cx| this.delete_current(cx))),
                )
            })
            .child(div().flex_1())
            .child(
                ui::text_button("run-modal-cancel", tr("Cancel"), false, ui)
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(DismissEvent))),
            )
            .child(
                ui::primary_button("run-modal-save", tr("Save"), can_save, ui)
                    .when(can_save, |btn| {
                        btn.on_click(cx.listener(|this, _, _, cx| this.save(cx)))
                    }),
            )
    }
}

fn field_block(label: &'static str, input: impl IntoElement, ui: UiColors) -> Div {
    div()
        .w_full()
        .flex()
        .flex_col()
        .gap_1()
        .child(
            div()
                .text_size(px(theme::TEXT_SM))
                .text_color(ui.text_muted)
                .child(label),
        )
        .child(input)
}

fn render_toml_preview(preview: &str, ui: UiColors) -> Div {
    div()
        .w_full()
        .flex()
        .flex_col()
        .gap_1()
        .child(ui::section_label(tr("Preview (.flux/run.toml)"), ui))
        .child(
            div()
                .w_full()
                .p_2p5()
                .rounded(px(RADIUS_SM))
                .bg(ui.input_background)
                .border_1()
                .border_color(ui.divider)
                .font_family(theme::code_font())
                .text_size(px(theme::TEXT_XS))
                .text_color(ui.text_soft)
                .child(preview.trim_end().to_string()),
        )
}

impl Render for RunConfigModal {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ui = Theme::ui(cx);
        let width = (f32::from(window.viewport_size().width) - 16.).clamp(320., MODAL_WIDTH);
        let compact = width < 540.;
        let height = ui::dialog_height(MODAL_HEIGHT, window);
        ui::dialog_width(ui::window(ui), width)
            .h(px(height))
            .key_context("RunConfigModal")
            .track_focus(&self.focus_handle)
            .flex()
            .flex_col()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_action(cx.listener(|_, _: &ModalDismiss, _, cx| cx.emit(DismissEvent)))
            .child(self.render_header(compact, ui, cx))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .flex()
                    .when(compact, |body| body.flex_col())
                    .child(self.render_sidebar(compact, ui, cx))
                    .child(self.render_form(compact, ui, cx)),
            )
            .child(self.render_footer(compact, ui, cx))
    }
}
