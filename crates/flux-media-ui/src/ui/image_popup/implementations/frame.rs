//! What is around the picture in the popup's window: the head with its buttons, the foot with who
//! showed it and what it is.

use gpui::prelude::*;
use gpui::{
    AnyElement, ClickEvent, Context, DismissEvent, Div, Entity, FontWeight, SharedString, div, px,
};

use crate::image_view::{ImageSource, ImageView};
use crate::ui::image_popup::{Dismiss, ImagePopup, NextPicture, PreviousPicture, separator};
use flux_base::components as ui;
use flux_base::i18n::tr;
use flux_base::icons::{IconName, icon};
use flux_base::theme::{self, UiColors};

/// The head of a big window, and the line under the picture.
const HEAD: f32 = 46.;

const FOOT: f32 = 40.;

impl ImagePopup {
    /// The name on the left; the zoom, the way to the neighbors, what can be done with the file
    /// and × on the right. `view` — the picture in sight, none for a video.
    pub(in crate::ui::image_popup) fn render_head(
        &self,
        view: Option<&Entity<ImageView>>,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let name = self.name(view, cx);
        let zoom = view.map(|view| {
            let image = view.read(cx);
            image.zoom_controls(view, image.target_scale(), ui, cx)
        });
        let several = self.pictures.len() > 1;
        div()
            .flex_none()
            .h(px(HEAD))
            .pl(px(16.))
            .pr(px(10.))
            .flex()
            .items_center()
            .gap(px(4.))
            .border_b_1()
            .border_color(ui.divider)
            .child(icon(IconName::Image, ui.text_muted).size(px(17.)))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .ml(px(5.))
                    .truncate()
                    .text_size(px(theme::TEXT_LG))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(name),
            )
            .when_some(zoom, |head, zoom| head.children(zoom).child(separator(ui)))
            .when(several, |head| {
                head.child(self.render_arrow(-1, ui, cx))
                    .child(
                        div()
                            .flex_none()
                            .whitespace_nowrap()
                            .text_size(px(theme::TEXT_SM))
                            .text_color(ui.text_muted)
                            .child(format!("{} / {}", self.index + 1, self.pictures.len())),
                    )
                    .child(self.render_arrow(1, ui, cx))
                    .child(separator(ui))
            })
            .children(self.file_buttons(view.is_some(), ui, cx))
            .child(
                ui::icon_button("image-popup-close", IconName::Close, ui)
                    .tooltip(ui::tooltip(tr("Close"), ui::shortcut_for(&Dismiss, cx)))
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(DismissEvent))),
            )
    }

    /// The file's name. What a chat shows has names of the plugin's own files: there the head says
    /// what the window is.
    fn name(&self, view: Option<&Entity<ImageView>>, cx: &Context<Self>) -> SharedString {
        if self.about.get(self.index).is_some() {
            return tr("Viewer").into();
        }
        match view {
            Some(view) => view.read(cx).title(),
            None => self
                .item_path()
                .and_then(|path| Some(path.file_name()?.to_string_lossy().into_owned()))
                .unwrap_or_else(|| tr("Video").to_string())
                .into(),
        }
    }

    /// Under the picture: who showed it, when and with what words (a chat's), and what it is — a
    /// picture's size and format, a video's length.
    pub(in crate::ui::image_popup) fn render_foot(
        &self,
        view: Option<&Entity<ImageView>>,
        ui: UiColors,
        cx: &Context<Self>,
    ) -> Div {
        let details = match (view, self.videos.get(self.index)) {
            (Some(view), _) => view.read(cx).details().join(" · "),
            (None, Some(Some(video))) => {
                format!("{}:{:02}", video.duration / 60, video.duration % 60)
            }
            (None, _) => String::new(),
        };
        let line = |text: SharedString| div().flex_none().whitespace_nowrap().child(text);
        div()
            .flex_none()
            .h(px(FOOT))
            .px(px(16.))
            .flex()
            .items_center()
            .gap(px(10.))
            .border_t_1()
            .border_color(ui.divider)
            .when_some(self.about.get(self.index), |foot, about| {
                foot.child(line(about.who.clone()).font_weight(FontWeight::SEMIBOLD))
                    .child(
                        line(about.when.clone())
                            .text_size(px(theme::TEXT_SM))
                            .text_color(ui.text_muted),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .child(about.text.clone()),
                    )
            })
            .child(
                line(details.into())
                    .text_size(px(theme::TEXT_SM))
                    .text_color(ui.text_muted),
            )
    }

    /// The previous item (`step` −1) or the next one; dimmed at the end of them.
    fn render_arrow(&self, step: isize, ui: UiColors, cx: &mut Context<Self>) -> AnyElement {
        let available = self.neighbor(step).is_some();
        let (id, mark, label, keys) = match step < 0 {
            true => (
                "image-popup-previous",
                IconName::ArrowLeft,
                tr("Previous Picture"),
                ui::shortcut_for(&PreviousPicture, cx),
            ),
            false => (
                "image-popup-next",
                IconName::ArrowRight,
                tr("Next Picture"),
                ui::shortcut_for(&NextPicture, cx),
            ),
        };
        let button = ui::icon_button(id, mark, ui)
            .tooltip(ui::tooltip(label, keys))
            .when(available, |button| {
                button.on_click(cx.listener(move |this, _, _, cx| this.go(step, cx)))
            });
        ui::available(button, available).into_any_element()
    }

    /// Open in Tab for a picture; saving, and for a file its folder and its app.
    fn file_buttons(&self, picture: bool, ui: UiColors, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let mut buttons = Vec::new();
        let mut add =
            |id: &'static str,
             mark: IconName,
             label: &'static str,
             act: fn(&mut Self, &mut gpui::Window, &mut Context<Self>)| {
                buttons.push(
                    ui::icon_button(id, mark, ui)
                        .tooltip(ui::tooltip(label, None))
                        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                            act(this, window, cx)
                        }))
                        .into_any_element(),
                );
            };
        if picture {
            add(
                "image-popup-open-in-tab",
                IconName::LayoutEditor,
                tr("Open in Tab"),
                |this, window, cx| this.open_in_tab(window, cx),
            );
        }
        let Some(source) = self.save_source() else {
            return buttons;
        };
        add(
            "image-popup-save",
            IconName::Download,
            tr("Save As…"),
            |this, window, cx| {
                if let Some(source) = this.save_source() {
                    source.save_as(window, cx);
                }
            },
        );
        if matches!(source, ImageSource::File(_)) {
            let reveal = match cfg!(target_os = "windows") {
                true => tr("Show in Explorer"),
                false => tr("Show in Finder"),
            };
            add(
                "image-popup-reveal",
                IconName::Folder,
                reveal,
                |this, _, cx| {
                    if let Some(path) = this.item_path() {
                        flux_base::system_open::reveal_path(&path, cx);
                    }
                },
            );
            add(
                "image-popup-open",
                IconName::ArrowUpRight,
                tr("Open"),
                |this, _, cx| {
                    if let Some(path) = this.item_path() {
                        flux_base::system_open::open_with_system(&path, cx);
                    }
                },
            );
        }
        buttons
    }
}
