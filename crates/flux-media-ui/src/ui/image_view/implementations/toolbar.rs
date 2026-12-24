//! The bar under a picture in a tab, its zoom controls (the popup's too), the switch of an SVG.

use std::path::Path;

use gpui::prelude::*;
use gpui::{
    AnyElement, App, ClickEvent, Context, Entity, FontWeight, SharedString, Window, div, px,
};

use crate::api::ImageViewEvent;
use crate::model::image_view::{details, is_svg};
use crate::ui::image_view::{ActualSize, FitToWindow, ImageView, Zoom, ZoomIn, ZoomOut};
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

    /// The bar under the picture: what it is on the left, the zoom and the file's actions on the
    /// right.
    pub(in crate::ui::image_view) fn render_bar(
        &self,
        scale: f32,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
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
            // In a narrow area the details give way to the buttons, a whole one at a time: what
            // doesn't fit wraps onto a row below the bar, out of sight — the first one too, as the
            // row never starts with it.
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
            .children(self.zoom_controls(&cx.entity(), scale, ui, cx))
            .child(div().flex_none().w(px(1.)).h(px(16.)).mx_1().bg(ui.divider))
            .children(self.file_actions(ui, cx))
    }

    /// Saving the picture; for a file, showing it in its folder, opening it in its app and, for an
    /// SVG, its text.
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
        let (shown, opened) = (path.clone(), path.clone());
        actions.push(
            button("image-tab-reveal", IconName::FolderOpen, reveal)
                .on_click(move |_, _, cx| flux_base::system_open::reveal_path(&shown, cx))
                .into_any_element(),
        );
        actions.push(
            button("image-tab-open", IconName::ArrowUpRight, tr("Open"))
                .on_click(move |_, _, cx| flux_base::system_open::open_with_system(&opened, cx))
                .into_any_element(),
        );
        if is_svg(&path) {
            let text = cx.listener(move |_, _: &ClickEvent, _, cx| {
                cx.emit(ImageViewEvent::EditAsText(path.clone()))
            });
            let switch = svg_switch("image-svg", false, ui, text, |_, _, _| {});
            actions.push(div().ml_1().child(switch).into_any_element());
        }
        actions
    }
}

/// Text | Preview — an SVG file's two views; `text` — which one is in sight. The SVG editor's bar
/// in the workspace shows the same pair.
pub fn svg_switch(
    id: &'static str,
    text: bool,
    ui: UiColors,
    on_text: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
    on_preview: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let segment = move |label: SharedString, on: bool| {
        div()
            .h(px(22.))
            .px_2()
            .flex()
            .items_center()
            .rounded(px(ui::RADIUS_XS))
            .text_size(px(theme::TEXT_SM))
            .when(on, |segment| {
                segment.bg(ui.pressed).text_color(ui.foreground)
            })
            .when(!on, |segment| {
                segment
                    .text_color(ui.text_muted)
                    .cursor_pointer()
                    .hover(move |style| style.text_color(ui.foreground))
            })
            .child(label)
    };
    div()
        .id(id)
        .flex_none()
        .p(px(2.))
        .flex()
        .items_center()
        .gap(px(2.))
        .rounded(px(ui::RADIUS_SM))
        .border_1()
        .border_color(ui.input_border)
        .child(
            segment(tr("Text").into(), text)
                .id(SharedString::from(format!("{id}-text")))
                .on_click(on_text),
        )
        .child(
            segment(tr("Preview").into(), !text)
                .id(SharedString::from(format!("{id}-preview")))
                .on_click(on_preview),
        )
}
