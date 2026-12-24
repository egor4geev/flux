//! The tabs' faces of the window.

use gpui::prelude::*;
use gpui::{FontWeight, SharedString, div, px};

use flux_base::icons::{IconName, icon};
use flux_base::tab_strip;
use flux_base::theme::UiColors;

pub(in crate::ui::window) fn tab_icon(is_log: bool) -> IconName {
    if is_log {
        IconName::GitLog
    } else {
        IconName::History
    }
}

/// How a tab looks as a ghost when it closes (`flux_base::tab_strip::Face`): its icon and title, in
/// the place of the tab's own.
pub(in crate::ui::window) fn tab_face(
    title: SharedString,
    is_log: bool,
    active: bool,
    ui: UiColors,
) -> tab_strip::Face {
    std::rc::Rc::new(move || {
        div()
            .size_full()
            .pl_2()
            .flex()
            .items_center()
            .gap_1p5()
            .border_1()
            .border_color(gpui::transparent_black())
            .text_color(if active { ui.foreground } else { ui.text_muted })
            .when(active, |face| face.font_weight(FontWeight::MEDIUM))
            .child(
                icon(
                    tab_icon(is_log),
                    if active { ui.foreground } else { ui.dim },
                )
                .size(px(13.)),
            )
            .child(div().whitespace_nowrap().child(title.clone()))
            .into_any_element()
    })
}
