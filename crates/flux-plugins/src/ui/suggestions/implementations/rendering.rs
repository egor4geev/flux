use std::cell::RefCell;

use gpui::prelude::*;
use gpui::{AnyElement, ClickEvent, Context, Div, SharedString, div, px};

use crate::PluginStore;
use crate::base::icons::IconName;
use crate::base::theme::{self, Theme, UiColors};
use crate::base::{components as ui, motion, settings};
use crate::catalog as plugin_catalog;
use crate::i18n::{tr, trf};
use crate::ui::suggestions::{Content, Frame, Links, Slot};

/// The least room of the banner's text beside its links: with less they go to the next line.
const TEXT_MIN: f32 = 150.;

thread_local! {
    /// The banner of each window, as it comes and goes ([`Slot`]).
    pub(in crate::ui::suggestions) static SLOTS: RefCell<Vec<Slot>> = const { RefCell::new(Vec::new()) };
}

/// The banner of `frame`: at rest as it is; sliding, in a room that grows or shrinks, the banner
/// coming down from under the tabs within it (fading in over the first half) or going back up,
/// fading out without input.
pub(in crate::ui::suggestions) fn draw<W: 'static>(
    store: gpui::WeakEntity<PluginStore>,
    frame: Frame,
    cx: &mut Context<W>,
) -> AnyElement {
    let measured = frame.height.clone();
    let banner = div()
        .flex_none()
        .relative()
        .px_2()
        .pt_1p5()
        .child(render(store, &frame.content, cx))
        // Its height, for the slide.
        .child(
            gpui::canvas(
                move |bounds, window, _| {
                    let height = f32::from(bounds.size.height);
                    if measured.replace(height) != height {
                        window.request_animation_frame();
                    }
                },
                |_, _, _, _| {},
            )
            .absolute()
            .size_full(),
        );
    let Some(shown) = frame.shown else {
        return banner.into_any_element();
    };
    let height = frame.height.get();
    let banner = match frame.leaving {
        None => banner.opacity((shown / 0.5).clamp(0., 1.)),
        Some(progress) => motion::leaving_style(banner, progress, (0.5, 0.)),
    }
    .transform_translate(px(0.), px(-height * (1. - shown)));
    let room = div()
        .flex_none()
        .flex()
        .flex_col()
        .overflow_hidden()
        .h(px(height * shown))
        .child(banner);
    match frame.leaving {
        None => room.into_any_element(),
        Some(_) => motion::inert(room).into_any_element(),
    }
}

/// The banner itself: the puzzle, what it says, its links.
fn render<W: 'static>(
    store: gpui::WeakEntity<PluginStore>,
    content: &Content,
    cx: &mut Context<W>,
) -> Div {
    let ui = Theme::ui(cx);
    let suggestion = &content.suggestion;
    let mut links: Vec<AnyElement> = Vec::new();
    match content.links {
        Links::Cancel => {
            let id = suggestion.entry.id.clone();
            links.push(
                link("plugin-suggestion-cancel", tr("Cancel"), ui)
                    .on_click(move |_, _, cx| plugin_catalog::cancel(&id, cx))
                    .into_any_element(),
            );
        }
        Links::Busy => {}
        Links::Offer => {
            let entry = suggestion.entry.clone();
            links.push(
                link(
                    "plugin-suggestion-install",
                    trf("Install {0}", &[&suggestion.language]),
                    ui,
                )
                .on_click(cx.listener(move |_, _: &ClickEvent, window, cx| {
                    plugin_catalog::install(entry.clone(), store.clone(), window, cx)
                }))
                .into_any_element(),
            );
            let kind = suggestion.kind.clone();
            let label = if kind.starts_with("*.") {
                tr("Ignore Extension")
            } else {
                tr("Ignore")
            };
            links.push(
                link("plugin-suggestion-ignore", label, ui)
                    .on_click(cx.listener(move |_, _: &ClickEvent, _, cx| {
                        settings::ignore_suggestion(&kind, cx);
                        cx.notify()
                    }))
                    .into_any_element(),
            );
        }
    }
    div()
        .px_3()
        .py_1p5()
        .flex()
        // In a narrow area the links go under the text.
        .flex_wrap()
        .items_center()
        .gap_x_2p5()
        .gap_y_1()
        .rounded(px(ui::RADIUS_SM))
        .bg(UiColors::tint(ui.accent, 0.10))
        .border_1()
        .border_color(UiColors::tint(ui.accent, 0.22))
        .text_size(px(theme::TEXT_SM))
        .child(
            crate::base::icons::icon(IconName::Puzzle, ui.accent_text)
                .size(px(14.))
                .flex_none(),
        )
        .child(
            div()
                .flex_1()
                .min_w(px(TEXT_MIN))
                .truncate()
                .text_color(ui.foreground)
                .child(content.text.clone()),
        )
        .children(links)
}

/// A link of the banner.
fn link(
    id: &'static str,
    label: impl Into<SharedString>,
    ui: UiColors,
) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .flex_none()
        .text_color(ui.accent_text)
        .font_weight(gpui::FontWeight::MEDIUM)
        .cursor_pointer()
        .hover(|style| style.underline())
        .child(label.into())
}
