use gpui::prelude::*;
use gpui::{AnyElement, ClickEvent, Context, SharedString, div, px};

use crate::base::components as ui;
use crate::base::icons::{IconName, icon};
use crate::base::theme::{self, Theme};
use crate::i18n::tr;
use crate::media::ui::now_playing::Playing;
use crate::workspace::Workspace;

/// The status bar's line while a voice or round message plays anywhere: ⏸ (▶ when paused), who
/// and where it is; a click pauses it or goes on.
pub fn status_item(cx: &mut Context<Workspace>) -> Option<AnyElement> {
    let weak = cx.try_global::<Playing>()?.conversation.clone()?;
    let conversation = weak.upgrade()?;
    let now = conversation.read(cx).now_playing()?;
    let ui = Theme::ui(cx);
    let seconds = now.position.as_secs();
    let label: SharedString = format!("{} · {}:{:02}", now.who, seconds / 60, seconds % 60).into();
    let glyph = match now.playing {
        true => div()
            .flex()
            .items_center()
            .gap(px(2.))
            .child(div().w(px(2.)).h(px(9.)).rounded(px(1.)).bg(ui.accent_text))
            .child(div().w(px(2.)).h(px(9.)).rounded(px(1.)).bg(ui.accent_text))
            .into_any_element(),
        false => icon(IconName::Play, ui.accent_text)
            .size(px(11.))
            .into_any_element(),
    };
    Some(
        div()
            .flex_none()
            .pr_1()
            .child(
                div()
                    .id("status-playing")
                    .h(px(20.))
                    .px_1p5()
                    .flex()
                    .items_center()
                    .gap_1p5()
                    .rounded(px(ui::RADIUS_SM))
                    .cursor_pointer()
                    .text_size(px(theme::TEXT_SM))
                    .text_color(ui.text_muted)
                    .hover(move |style| style.bg(ui.hover))
                    .tooltip(ui::tooltip(
                        if now.playing { tr("Pause") } else { tr("Play") },
                        None,
                    ))
                    .on_click(move |_: &ClickEvent, _, cx| {
                        weak.update(cx, |conversation, cx| conversation.toggle_now_playing(cx))
                            .ok();
                    })
                    .child(div().w(px(11.)).flex().justify_center().child(glyph))
                    .child(div().max_w(px(260.)).truncate().child(label)),
            )
            .into_any_element(),
    )
}
