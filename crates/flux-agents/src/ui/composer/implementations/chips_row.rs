//! The chips above the field: the editor's file, a plugin's texts, pictures, a note.

use std::rc::Rc;
use std::sync::Arc;

use gpui::prelude::*;
use gpui::{
    AnyElement, ClickEvent, Context, Div, ElementId, Image, ObjectFit, SharedString, Stateful,
    Window, canvas, div, img, px,
};

use crate::ui::composer::{Chips, Composer, preview_images};
use flux_base::components::{self as ui, RADIUS_SM};
use flux_base::i18n::{tr, trf};
use flux_base::icons::{IconName, file_icon, icon};
use flux_base::motion::{self, Appear};
use flux_base::theme::{self, UiColors};

const CHIP_HEIGHT: f32 = 28.;
const CHIP_WIDTH: f32 = 220.;
const THUMBNAIL_SIZE: f32 = 44.;

/// A chip: its icon, its name, and × at its end.
fn chip(
    id: impl Into<ElementId>,
    glyph: AnyElement,
    label: impl Into<SharedString>,
    goes: &str,
    remove: Stateful<Div>,
    ui: UiColors,
) -> Stateful<Div> {
    div()
        .id(id)
        .h(px(CHIP_HEIGHT))
        .max_w(px(CHIP_WIDTH))
        .pl(px(8.))
        .pr(px(4.))
        .flex()
        .items_center()
        .gap(px(6.))
        .rounded(px(RADIUS_SM))
        .bg(ui.hover)
        .border_1()
        .border_color(ui.divider)
        .text_size(px(theme::TEXT_SM))
        .text_color(ui.text_soft)
        .tooltip(ui::tooltip(
            trf("{0} goes with the message", &[&goes]),
            None,
        ))
        .child(glyph)
        .child(div().min_w_0().truncate().child(label.into()))
        .child(
            remove
                .size(px(20.))
                .flex_none()
                .tooltip(ui::tooltip(tr("Remove"), None)),
        )
}

impl Composer {
    /// The row of chips: measured, it folds away from its height when they go with a message.
    pub(in crate::ui::composer) fn render_chips(
        &mut self,
        gap: f32,
        ui: UiColors,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if !self.shell_mode {
            let own = Chips {
                context: self.shown_context().cloned(),
                attachments: self.attachments.clone(),
                images: self.images.clone(),
                board_annotations: self.board_annotations.clone(),
                notice: self.notice.clone(),
            };
            if !own.is_empty() {
                self.chips_leaving = None;
                let height = self.chips_height.clone();
                let measure = canvas(
                    move |bounds, _, _| height.set(bounds.size.height.into()),
                    |_, _, _, _| {},
                );
                return Some(
                    div()
                        .relative()
                        .child(self.chips_row(&own, ui, cx))
                        .child(measure.absolute().size_full())
                        .into_any_element(),
                );
            }
        }
        self.chips_leaving.take_if(|leaving| leaving.done());
        let leaving = self.chips_leaving.as_ref()?;
        let progress = leaving.progress(window);
        let row = div().child(self.chips_row(&leaving.value, ui, cx));
        Some(
            div()
                .h(px(self.chips_height.get() * (1. - progress)))
                // The card's gap goes with the row.
                .mb(px(-gap * progress))
                .overflow_hidden()
                .child(motion::inert(motion::leaving_style(
                    row,
                    progress,
                    (0., 1.),
                )))
                .into_any_element(),
        )
    }

    fn chips_row(&self, chips: &Chips, ui: UiColors, cx: &mut Context<Self>) -> Div {
        let attachments: Vec<AnyElement> = chips
            .attachments
            .iter()
            .enumerate()
            .map(|(index, given)| {
                let remove =
                    ui::icon_button(("claude-attachment-remove", index), IconName::Close, ui)
                        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                            cx.stop_propagation();
                            if index < this.attachments.len() {
                                this.attachments.remove(index);
                            }
                            cx.notify();
                        }));
                let glyph = icon(IconName::Paperclip, ui.text_muted).size(px(13.));
                let chip = chip(
                    ("claude-attachment-chip", index),
                    glyph.into_any_element(),
                    given.label.clone(),
                    &given.label,
                    remove,
                    ui,
                );
                // A chip that joins pops in.
                Appear::pop((0.5, 0.5)).apply(("claude-attachment-chip-appear", index), chip)
            })
            .collect();
        let context = chips.context.as_ref().map(|context| {
            let remove = ui::icon_button("claude-context-remove", IconName::Close, ui).on_click(
                cx.listener(|this, _: &ClickEvent, _, cx| {
                    cx.stop_propagation();
                    this.context_hidden = true;
                    cx.notify();
                }),
            );
            let glyph = file_icon(&context.path, &ui).render().size(px(13.));
            let chip = chip(
                "claude-context-chip",
                glyph.into_any_element(),
                context.label(),
                &context.mention(),
                remove,
                ui,
            );
            Appear::pop((0.5, 0.5)).apply("claude-context-chip-appear", chip)
        });
        let pictures: Rc<[Arc<Image>]> = chips.images.iter().cloned().collect();
        let thumbnails: Vec<AnyElement> = (0..pictures.len())
            .map(|index| self.thumbnail(&pictures, index, ui, cx))
            .collect();
        let notice = chips.notice.clone().map(|notice| {
            div()
                .flex()
                .items_center()
                .gap(px(6.))
                .text_size(px(theme::TEXT_SM))
                .text_color(ui.warning)
                .child(
                    icon(IconName::Warning, ui.warning)
                        .size(px(13.))
                        .flex_none(),
                )
                .child(div().min_w_0().child(notice))
        });
        let board_notes = self.render_board_annotation_chips(&chips.board_annotations, ui, cx);
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(6.))
            .px(px(2.))
            .children(board_notes)
            .children(attachments)
            .children(context)
            .children(thumbnails)
            .children(notice)
    }

    /// A picture: a click shows them all in the popup, this one in sight.
    fn thumbnail(
        &self,
        pictures: &Rc<[Arc<Image>]>,
        index: usize,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let image = pictures[index].clone();
        let id = image.id();
        let shown = pictures.clone();
        let remove = div()
            .id(("claude-image-remove", index))
            .absolute()
            .top(px(2.))
            .right(px(2.))
            .size(px(17.))
            .flex()
            .items_center()
            .justify_center()
            .rounded_full()
            .bg(ui.elevated)
            .border_1()
            .border_color(ui.elevated_border)
            .cursor_pointer()
            .opacity(0.)
            .group_hover("claude-image", |style| style.opacity(1.))
            .tooltip(ui::tooltip(tr("Remove"), None))
            .child(icon(IconName::Close, ui.foreground).size(px(10.)))
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                // Removing it doesn't open it.
                cx.stop_propagation();
                this.images.retain(|image| image.id() != id);
                cx.notify();
            }));
        let thumbnail = div()
            .id(("claude-image", index))
            .group("claude-image")
            .relative()
            .size(px(THUMBNAIL_SIZE))
            .flex_none()
            .rounded(px(RADIUS_SM))
            .border_1()
            .border_color(ui.divider)
            .overflow_hidden()
            .cursor_pointer()
            .hover(move |style| style.border_color(ui.accent))
            // The click is the thumbnail's: the card would take the focus back to the field.
            .on_click(move |_, window, cx| {
                cx.stop_propagation();
                preview_images(&shown, index, window, cx)
            })
            .child(
                img(image)
                    .size_full()
                    .rounded(px(RADIUS_SM - 1.))
                    .object_fit(ObjectFit::Cover),
            )
            .child(remove);
        Appear::pop((0.5, 0.5)).apply(
            ElementId::NamedInteger("claude-image-appear".into(), id),
            thumbnail,
        )
    }
}
