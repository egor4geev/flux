//! The bar under a picture in a tab, its zoom controls (the popup's too).

use std::path::Path;

use gpui::prelude::*;
use gpui::{AnyElement, App, ClickEvent, Context, Entity, FontWeight, Window, div, px};

use crate::model::image_view::details;
use crate::ui::image_view::{ActualSize, FitToWindow, ImageView, Place, Zoom, ZoomIn, ZoomOut};
use flux_base::components as ui;
use flux_base::i18n::{tr, trf};
use flux_base::icons::IconName;
use flux_base::theme::{self, UiColors};

/// The side of the bar's buttons.
const BUTTON: f32 = 26.;

impl ImageView {
    /// What there is to say of the picture, piece by piece ([`details`]).
    pub fn details(&self) -> Vec<String> {
        details(self.natural_size(), self.bytes, self.format)
    }

    /// The scale a toolbar shows when it is drawn before the picture (the popup's): where a zoom
    /// glide goes, as the glide's last frame redraws only the picture.
    pub fn target_scale(&self) -> f32 {
        self.step_base()
    }

    /// The zoom of `view` (this one): −, how large the picture is (`scale`), +, Fit and 1 : 1.
    pub fn zoom_controls(
        &self,
        view: &Entity<Self>,
        scale: f32,
        ui: UiColors,
        cx: &App,
    ) -> [AnyElement; 5] {
        let zoom = self.target_zoom();
        let fit = zoom == Zoom::Fit;
        let actual = zoom == Zoom::Scale(1.);
        let shown = if fit {
            tr("Fitted").to_string()
        } else {
            trf("{0}%", &[&(scale * 100.).round()])
        };
        let on = |view: &Entity<Self>, act: fn(&mut Self, &mut Window, &mut Context<Self>)| {
            let view = view.clone();
            move |_: &ClickEvent, window: &mut Window, cx: &mut App| {
                view.update(cx, |view, cx| act(view, window, cx))
            }
        };
        [
            ui::icon_button("image-zoom-out", IconName::Minus, ui)
                .size(px(BUTTON))
                .tooltip(ui::tooltip(tr("Zoom Out"), ui::shortcut_for(&ZoomOut, cx)))
                .on_click(on(view, |view, window, cx| {
                    view.zoom_out(&ZoomOut, window, cx)
                }))
                .into_any_element(),
            // On one line whatever the interface's scale: "200%" mustn't wrap onto the details.
            div()
                .flex_none()
                .min_w(px(52.))
                .flex()
                .justify_center()
                .whitespace_nowrap()
                .font_weight(FontWeight::MEDIUM)
                .text_color(ui.foreground)
                .child(shown)
                .into_any_element(),
            ui::icon_button("image-zoom-in", IconName::Plus, ui)
                .size(px(BUTTON))
                .tooltip(ui::tooltip(tr("Zoom In"), ui::shortcut_for(&ZoomIn, cx)))
                .on_click(on(view, |view, window, cx| {
                    view.zoom_in(&ZoomIn, window, cx)
                }))
                .into_any_element(),
            ui::toggle_button("image-fit", IconName::Fit, fit, ui)
                .w(px(BUTTON + 4.))
                .h(px(BUTTON))
                .tooltip(ui::tooltip(
                    tr("Fit to Window"),
                    ui::shortcut_for(&FitToWindow, cx),
                ))
                .on_click(on(view, |view, window, cx| {
                    view.fit_to_window(&FitToWindow, window, cx)
                }))
                .into_any_element(),
            div()
                .id("image-actual-size")
                .flex_none()
                .h(px(BUTTON))
                .px_2()
                .flex()
                .items_center()
                .rounded(px(ui::RADIUS_SM))
                .whitespace_nowrap()
                .text_color(if actual {
                    ui.accent_text
                } else {
                    ui.text_muted
                })
                .when(actual, |button| button.bg(ui.accent_soft))
                .when(!actual, |button| {
                    button.hover(move |style| style.bg(ui.hover).text_color(ui.foreground))
                })
                .cursor_pointer()
                .child("1 : 1")
                .tooltip(ui::tooltip(
                    tr("Actual Size"),
                    ui::shortcut_for(&ActualSize, cx),
                ))
                .on_click(on(view, |view, window, cx| {
                    view.actual_size(&ActualSize, window, cx)
                }))
                .into_any_element(),
        ]
    }

    /// The bar under the picture: what it is on the left, the zoom and — in a tab — the file's actions
    /// on the right.
    pub(in crate::ui::image_view) fn render_bar(
        &self,
        scale: f32,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let mut buttons = Vec::from(self.zoom_controls(&cx.entity(), scale, ui, cx));
        if self.place == Place::Tab {
            let mut actions = self.file_actions(ui, cx).into_iter();
            // The line between the two groups comes with the first button after it.
            buttons.push(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(div().w(px(1.)).h(px(16.)).mx_1().bg(ui.divider))
                    .children(actions.next())
                    .into_any_element(),
            );
            buttons.extend(actions);
        }
        div()
            .flex_none()
            .h(px(36.))
            .pl(px(15.))
            .pr(px(12.))
            .flex()
            .items_center()
            .gap(px(6.))
            .border_t_1()
            .border_color(ui.divider)
            .text_size(px(theme::TEXT_SM))
            .text_color(ui.text_muted)
            // In a narrow area the details give way to the buttons, a whole one at a time, and then
            // the last buttons to the first: what doesn't fit wraps onto a row below the bar, out of
            // sight — the first detail too, as the row never starts with it.
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .overflow_hidden()
                    .flex()
                    .flex_wrap()
                    .whitespace_nowrap()
                    .child(div().flex_none().w(px(1.)).h_full())
                    .children(self.details().into_iter().map(|detail| {
                        div()
                            .flex_none()
                            .h_full()
                            .pr(px(14.))
                            .flex()
                            .items_center()
                            .child(detail)
                    })),
            )
            .child(
                div()
                    .min_w_0()
                    .h_full()
                    .overflow_hidden()
                    .flex()
                    .flex_wrap()
                    .gap_x(px(6.))
                    .children(buttons.into_iter().map(|button| {
                        let place = div().flex_none().h_full().flex().items_center();
                        place.child(button)
                    })),
            )
    }

    /// Saving the picture; for a file, showing it in its folder and opening it in its app.
    fn file_actions(&self, ui: UiColors, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let button = |id: &'static str, name: IconName, label: &'static str| {
            ui::icon_button(id, name, ui)
                .size(px(BUTTON))
                .tooltip(ui::tooltip(label, None))
        };
        let save = button("image-tab-save", IconName::Download, tr("Save As…")).on_click(
            cx.listener(|this, _: &ClickEvent, window, cx| this.source.clone().save_as(window, cx)),
        );
        let mut actions = vec![save.into_any_element()];
        let Some(path) = self.path().map(Path::to_path_buf) else {
            return actions;
        };
        let reveal = if cfg!(target_os = "windows") {
            tr("Show in Explorer")
        } else {
            tr("Show in Finder")
        };
        let shown = path.clone();
        actions.push(
            button("image-tab-reveal", IconName::FolderOpen, reveal)
                .on_click(move |_, _, cx| flux_base::system_open::reveal_path(&shown, cx))
                .into_any_element(),
        );
        actions.push(
            button("image-tab-open", IconName::ArrowUpRight, tr("Open"))
                .on_click(move |_, _, cx| flux_base::system_open::open_with_system(&path, cx))
                .into_any_element(),
        );
        actions
    }
}
