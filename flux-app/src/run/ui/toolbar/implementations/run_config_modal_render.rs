use flux_run::RunKind;
use gpui::prelude::*;
use gpui::{
    Context, Div, Entity, FontWeight, MouseButton, Render, SharedString, Stateful, Window, div, px,
};

use crate::base::components::{self as ui, RADIUS_SM, RADIUS_XS};
use crate::base::icons::{IconName, icon};
use crate::base::input::TextInput;
use crate::base::motion;
use crate::base::sheet;
use crate::base::theme::{self, Theme, UiColors};
use crate::i18n::tr;
use crate::run::actions::{ModalDismiss, ModalSave};
use crate::run::model::toolbar::{ConfigBook, ConfigFault};
use crate::run::ui::toolbar::implementations::run_config_modal::explain_fault;
use crate::run::ui::toolbar::structs::config_fields::ConfigFields;
use crate::run::ui::toolbar::structs::run_config_modal::RunConfigModal;

const MODAL_WIDTH: f32 = 720.;
const MODAL_HEIGHT: f32 = 510.;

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
            sheet::stop(ui::icon_button("run-modal-add", IconName::Plus, ui), ui)
                .flex_none()
                .tooltip(ui::tooltip(tr("New configuration"), None))
                .on_click(cx.listener(|this, _, window, cx| this.start_new_draft(window, cx)))
        });
        let close = ui::icon_button("run-modal-close", IconName::Close, ui)
            .flex_none()
            .tooltip(ui::tooltip(tr("Close"), Some("⎋".into())))
            .on_click(cx.listener(|this, _, window, cx| this.close(window, cx)));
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

    fn render_form(&self, compact: bool, ui: UiColors, cx: &Context<Self>) -> Stateful<Div> {
        let fields = self.fields.as_ref();
        let preview = self.book.as_ref().and_then(ConfigBook::preview);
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
            .children(fields.map(|fields| self.render_name_row(fields, compact, ui, cx)))
            .children(fields.map(|fields| {
                let error = self.error(|fault| {
                    matches!(fault, ConfigFault::NoCommand | ConfigFault::BadCommand)
                });
                field_block("run-command", tr("Command"), &fields.command, error, ui)
            }))
            .children(fields.map(|fields| self.render_folder_row(fields, ui)))
            .children(fields.map(|fields| self.render_env_section(fields, ui, cx)))
            .children(preview.map(|config| {
                render_toml_preview(&flux_run::render_single_toml_preview(&config), ui)
            }))
    }

    /// What is wrong with a field, if the fault `is_its`.
    fn error(&self, is_its: fn(&ConfigFault) -> bool) -> Option<SharedString> {
        let fault = self.fault.filter(is_its)?;
        Some(explain_fault(fault).into())
    }

    fn render_name_row(
        &self,
        fields: &ConfigFields,
        compact: bool,
        ui: UiColors,
        cx: &Context<Self>,
    ) -> Div {
        let error = self.error(|fault| matches!(fault, ConfigFault::NoName));
        div()
            .w_full()
            .flex()
            .flex_none()
            .when(compact, |row| row.flex_col().gap_1())
            .when(!compact, |row| row.flex_wrap().items_start().gap_3())
            .child(
                div()
                    .when(compact, |name| name.w_full().flex_none())
                    .when(!compact, |name| name.flex_1().min_w(px(180.)))
                    .child(field_block("run-name", tr("Name"), &fields.name, error, ui)),
            )
            .child(self.render_kind_picker(fields.kind, ui, cx))
    }

    fn render_folder_row(&self, fields: &ConfigFields, ui: UiColors) -> Div {
        let error = self.error(|fault| matches!(fault, ConfigFault::BadPreLaunch));
        div()
            .w_full()
            .flex()
            .flex_wrap()
            .items_start()
            .gap_3()
            .child(div().flex_1().min_w(px(180.)).child(field_block(
                "run-folder",
                tr("Working directory"),
                &fields.cwd,
                None,
                ui,
            )))
            .child(div().flex_1().min_w(px(180.)).child(field_block(
                "run-before",
                tr("Before launch"),
                &fields.pre_launch,
                error,
                ui,
            )))
    }

    fn render_kind_picker(&self, kind: RunKind, ui: UiColors, cx: &Context<Self>) -> Div {
        let chosen = match kind {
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

    fn render_env_section(&self, fields: &ConfigFields, ui: UiColors, cx: &Context<Self>) -> Div {
        let add = sheet::stop(div().id("run-modal-add-env"), ui)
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
            .on_click(cx.listener(|this, _, window, cx| this.add_env_row(window, cx)))
            .child(icon(IconName::Plus, ui.accent_text).size(px(12.)))
            .child(tr("Add"));
        let rows =
            fields.env.iter().enumerate().map(|(idx, row)| {
                div()
                    .w_full()
                    .flex()
                    .items_center()
                    .gap_1p5()
                    .child(div().w(px(140.)).flex_none().child(row.key.clone()))
                    .child(div().flex_1().min_w_0().child(row.value.clone()))
                    .child(
                        sheet::stop(
                            ui::icon_button(("run-env-del", idx), IconName::Close, ui),
                            ui,
                        )
                        .tooltip(ui::tooltip(tr("Remove variable"), None))
                        .on_click(cx.listener(
                            move |this, _, window, cx| this.remove_env_row(idx, window, cx),
                        )),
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
            .child(under_field(
                "run-variables",
                self.error(|fault| {
                    matches!(
                        fault,
                        ConfigFault::BadVariable(_) | ConfigFault::SameVariable(_)
                    )
                }),
                ui,
            ))
    }

    fn render_footer(&self, compact: bool, ui: UiColors, cx: &Context<Self>) -> Div {
        let delete = self.can_delete().then(|| {
            sheet::stop(
                ui::text_button("run-modal-delete", tr("Delete"), true, ui),
                ui,
            )
            .on_click(cx.listener(|this, _, window, cx| this.delete_current(window, cx)))
        });
        let cancel = sheet::stop(
            ui::text_button("run-modal-cancel", tr("Cancel"), false, ui),
            ui,
        )
        .on_click(cx.listener(|this, _, window, cx| this.close(window, cx)));
        let ready = !self.is_locked();
        let save = match self.writing {
            true => ui::busy_button("run-modal-save", Some(tr("Save").into()), true, ui)
                .into_any_element(),
            false if ready => sheet::stop(
                ui::primary_button("run-modal-save", tr("Save"), true, ui),
                ui,
            )
            .on_click(cx.listener(|this, _, window, cx| this.save(window, cx)))
            .into_any_element(),
            false => ui::primary_button("run-modal-save", tr("Save"), false, ui).into_any_element(),
        };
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
            .children(delete)
            .child(div().flex_1())
            .child(cancel)
            .child(save)
    }
}

/// A field under its label, with what is wrong with it below.
fn field_block(
    id: &'static str,
    label: &'static str,
    input: &Entity<TextInput>,
    error: Option<SharedString>,
    ui: UiColors,
) -> Div {
    div()
        .w_full()
        .flex()
        .flex_col()
        .child(
            div()
                .pb_1()
                .text_size(px(theme::TEXT_SM))
                .text_color(ui.text_muted)
                .child(label),
        )
        .child(input.clone())
        .child(under_field(id, error, ui))
}

/// The error of a field, below it.
fn under_field(id: &'static str, error: Option<SharedString>, ui: UiColors) -> impl IntoElement {
    motion::glide_height(
        id,
        div().children(error.map(|error| {
            motion::Appear::fade().apply(
                error.clone(),
                div()
                    .pt_1()
                    .text_size(px(theme::TEXT_SM))
                    .text_color(ui.error)
                    .child(error),
            )
        })),
    )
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
        let frame = sheet::walked(ui::window(ui), &self.focus_handle);
        ui::dialog_width(frame, width)
            .h(px(height))
            .key_context(format!("{} RunConfigModal", sheet::SHEET).as_str())
            .track_focus(&self.focus_handle)
            .flex()
            .flex_col()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_action(cx.listener(|this, _: &ModalDismiss, window, cx| this.close(window, cx)))
            .on_action(cx.listener(|this, _: &ModalSave, window, cx| this.save(window, cx)))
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
