//! The form's window: the head, the two columns (one under the other in a narrow window), the foot.

use flux_platform::paths::tilde;
use gpui::prelude::*;
use gpui::{Context, Div, FontWeight, Render, ScrollWheelEvent, Window, div, px};

use super::fields::ringed;
use crate::base::components::{self as ui, NoticeKind, RADIUS_XL};
use crate::base::icons::{IconName, icon};
use crate::base::keymap::{self, KeyOs};
use crate::base::theme::{self, Theme, UiColors};
use crate::i18n::{tr, trf};
use crate::project::ui::new_project::{CreatedProject, NewProjectForm, Phase, Stop};

const WIDTH: f32 = 846.;
/// Between the window's edges and the form.
const MARGIN: f32 = 20.;
/// A narrower form has the preview under the fields.
const TWO_COLUMNS: f32 = 690.;
/// The left column's part of the width.
const FIELDS: f32 = 0.56;
const BODY_HEIGHT: f32 = 422.;
/// The head and the foot: the rest of the form's height scrolls.
const HEAD: f32 = 64.;
const FOOT: f32 = 62.;

impl Render for NewProjectForm {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ui = Theme::ui(cx);
        let width = (f32::from(window.viewport_size().width) - 2. * MARGIN).min(WIDTH);
        let room = ui::dialog_height(f32::MAX, window) - HEAD - FOOT - 2.;
        let body = match self.phase.clone() {
            Phase::Created(project) => self.render_created(&project, ui),
            _ => self.render_columns(width - 2., window, cx),
        };
        ui::window(ui)
            .id("new-project")
            .track_focus(&self.focus)
            .occlude()
            // The fields stand on the editor's color; the preview beside them, on an island's.
            .bg(ui.editor)
            .w(px(width))
            .on_key_down(cx.listener(Self::on_key))
            .child(self.render_head(ui, cx))
            .child(
                div()
                    .id("new-project-body")
                    .w_full()
                    .max_h(px(room))
                    .overflow_y_scroll()
                    // The open list stands at its field, which moves away under it.
                    .on_scroll_wheel(cx.listener(|this, _: &ScrollWheelEvent, _, cx| {
                        if this.menu.is_some() {
                            this.close_menu(cx);
                        }
                    }))
                    .child(body),
            )
            .child(self.render_foot(ui, window, cx))
            .children(self.render_menu(window, cx))
    }
}

impl NewProjectForm {
    fn render_head(&self, ui: UiColors, cx: &mut Context<Self>) -> Div {
        div()
            .flex_none()
            .h(px(HEAD))
            .px_6()
            .flex()
            .items_center()
            .gap(px(11.))
            .border_b_1()
            .border_color(ui.divider)
            .child(icon(IconName::FolderPlus, ui.accent_text).size(px(20.)))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(px(17.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(tr("Start a New Project")),
            )
            .child(
                ui::icon_button("new-project-close", IconName::Close, ui)
                    .tooltip(ui::tooltip(tr("Close"), Some("⎋".into())))
                    .on_click(cx.listener(|this, _, _, cx| this.close(cx))),
            )
    }

    fn render_columns(&self, width: f32, window: &Window, cx: &mut Context<Self>) -> Div {
        let ui = Theme::ui(cx);
        let failure = self
            .failure
            .clone()
            .map(|failure| ui::notice(NoticeKind::Error, failure, ui));
        if width < TWO_COLUMNS {
            let inner = width - 2. * 18.;
            return div()
                .w(px(width))
                .child(
                    div()
                        .px(px(18.))
                        .py(px(15.))
                        .flex()
                        .flex_col()
                        .gap_4()
                        .child(self.render_fields(inner, window, cx))
                        .children(failure),
                )
                .child(
                    div()
                        .px(px(18.))
                        .py(px(15.))
                        .bg(ui.island)
                        .border_t_1()
                        .border_color(ui.divider)
                        .child(self.render_preview(cx)),
                );
        }
        let left = (width * FIELDS).round();
        div()
            .w(px(width))
            .min_h(px(BODY_HEIGHT))
            .flex()
            .child(
                div()
                    .flex_none()
                    .w(px(left))
                    .px_6()
                    .py_5()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .child(self.render_fields(left - 48., window, cx))
                    .children(failure),
            )
            .child(
                div()
                    .flex_none()
                    .w(px(width - left))
                    .px(px(22.))
                    .py_5()
                    .bg(ui.island)
                    .border_l_1()
                    .border_color(ui.divider)
                    .child(self.render_preview(cx)),
            )
    }

    /// The files are there and the project isn't open: the question where to open it was put off.
    fn render_created(&self, project: &CreatedProject, ui: UiColors) -> Div {
        div()
            .w_full()
            .p_6()
            .flex()
            .flex_col()
            .gap_4()
            .child(ui::notice(
                NoticeKind::Info,
                trf(
                    "The project is created in {0}, but isn’t open yet.",
                    &[&tilde(&project.root)],
                ),
                ui,
            ))
            .children(project.task.as_ref().map(|task| {
                div()
                    .flex()
                    .flex_col()
                    .gap_1p5()
                    .text_size(px(13.))
                    .child(
                        div()
                            .text_color(ui.text_muted)
                            .child(tr("The first task will go once the project opens:")),
                    )
                    .child(div().w_full().child(task.text.clone()))
            }))
    }

    fn render_foot(&self, ui: UiColors, window: &Window, cx: &mut Context<Self>) -> Div {
        let writing = self.is_writing();
        let created = matches!(self.phase, Phase::Created(_));
        let cancel = ui::text_button(
            "new-project-cancel",
            if created { tr("Close") } else { tr("Cancel") },
            false,
            ui,
        );
        let cancel = ringed(cancel, self.is_on(Stop::Cancel, window), ui)
            .on_click(cx.listener(|this, _, _, cx| this.close(cx)));
        let create = if writing {
            ui::busy_button(
                "new-project-creating",
                Some(tr("Creating…").into()),
                true,
                ui,
            )
        } else {
            let label = if created {
                tr("Open Project")
            } else {
                tr("Create Project")
            };
            let button = ui::primary_button("new-project-create", label, true, ui);
            ringed(button, self.is_on(Stop::Create, window), ui)
                .tooltip(ui::tooltip(
                    label,
                    Some(keymap::label(KeyOs::current(), "⌘↵").into_owned().into()),
                ))
                .on_click(cx.listener(|this, _, window, cx| this.create(window, cx)))
        };
        div()
            .flex_none()
            .min_h(px(FOOT))
            .px(px(22.))
            .flex()
            .items_center()
            .gap(px(10.))
            .rounded_b(px(RADIUS_XL))
            .border_t_1()
            .border_color(ui.divider)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_size(px(theme::TEXT_SM))
                    .text_color(ui.text_muted)
                    .when(!created, |note| {
                        note.child(tr(
                            "Flux writes only these files and runs nothing by itself.",
                        ))
                    }),
            )
            .child(cancel)
            .child(create)
    }
}
