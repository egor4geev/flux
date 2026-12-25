//! The bar over the feed of what plays with sound: a voice message or a round one.

use gpui::prelude::*;
use gpui::{AnyElement, ClickEvent, Context, Div, Stateful, canvas, div, px, relative};

use crate::base::components as ui;
use crate::base::icons::{IconName, icon};
use crate::base::theme::{self, Theme, UiColors};
use crate::i18n::tr;
use crate::media::now_playing;
use crate::model::conversation::media::{clock, sound_parts, step_in};
use crate::ui::conversation::media::{NowPlaying, pause_glyph, play_glyph, speed_pill};
use crate::ui::conversation::view::Conversation;

const HEIGHT: f32 = 36.;

const BUTTON: f32 = 26.;

/// The line of progress along the bar's bottom.
const LINE: f32 = 2.;

impl Conversation {
    /// The bar over the feed while a voice message or a round one with sound plays here (or is
    /// paused); none — nothing does.
    pub(crate) fn render_playing_bar(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let now = self.now_playing()?;
        let ui = Theme::ui(cx);
        let fraction =
            (now.position.as_secs_f32() / now.duration.as_secs_f32().max(0.001)).clamp(0., 1.);
        let volume = now_playing::volume(cx);
        let parts = sound_parts(&self.order, &self.messages);
        let at = (now.message.as_str(), now.part);
        let before = step_in(&parts, at, false).is_some();
        let after = step_in(&parts, at, true).is_some();
        let time = div()
            .flex_none()
            .px(px(6.))
            .whitespace_nowrap()
            .text_color(ui.text_muted)
            .child(format!("{} / {}", clock(now.position), clock(now.duration)));
        let speed = speed_pill("fg-playing-speed", now_playing::speed(cx), ui)
            .tooltip(ui::tooltip(tr("Speed"), None))
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                cx.stop_propagation();
                this.cycle_speed(cx)
            }));
        let stop = ui::icon_button("fg-playing-stop", IconName::Close, ui)
            .tooltip(ui::tooltip(tr("Stop"), None))
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                cx.stop_propagation();
                this.stop_sound(cx)
            }));
        let progress = div()
            .absolute()
            .left_0()
            .right_0()
            .bottom_0()
            .h(px(LINE))
            .child(div().h_full().bg(ui.accent).w(relative(fraction)));
        Some(
            div()
                .id("fg-playing")
                .relative()
                .flex_none()
                .h(px(HEIGHT))
                .px(px(8.))
                .flex()
                .items_center()
                .gap(px(4.))
                .border_b_1()
                .border_color(ui.divider)
                .text_size(px(theme::TEXT_SM))
                .child(skip_button(before, false, ui, cx))
                .child(toggle_button(&now, ui, cx))
                .child(skip_button(after, true, ui, cx))
                .child(div().w(px(6.)))
                .child(title(&now, ui, cx))
                .child(time)
                .child(speed)
                .child(self.volume_button(volume, ui, cx))
                .child(stop)
                .child(progress)
                .children(self.render_volume(volume, cx))
                .into_any_element(),
        )
    }

    fn volume_button(&self, volume: f32, ui: UiColors, cx: &mut Context<Self>) -> Div {
        let anchor = self.media.volume_anchor.clone();
        let glyph = match volume <= 0. {
            true => IconName::VolumeOff,
            false => IconName::Volume,
        };
        let button = ui::icon_button("fg-playing-volume", glyph, ui)
            .when(!self.media.volume_open, |button| {
                button.tooltip(ui::tooltip(tr("Volume"), None))
            })
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                cx.stop_propagation();
                this.media.volume_open = !this.media.volume_open;
                cx.notify();
            }));
        div().relative().flex_none().child(button).child(
            canvas(
                move |bounds, _, _| anchor.set(Some(bounds)),
                |_, _, _, _| {},
            )
            .absolute()
            .inset_0(),
        )
    }
}

fn button(id: &'static str, ui: UiColors) -> Stateful<Div> {
    div()
        .id(id)
        .flex_none()
        .size(px(BUTTON))
        .rounded(px(ui::RADIUS_SM))
        .flex()
        .items_center()
        .justify_center()
        .text_color(ui.text_muted)
}

/// To the sound before or after it in the feed.
fn skip_button(
    enabled: bool,
    forward: bool,
    ui: UiColors,
    cx: &mut Context<Conversation>,
) -> Stateful<Div> {
    let (id, glyph, tip) = match forward {
        true => ("fg-playing-next", IconName::SkipForward, tr("Play Next")),
        false => ("fg-playing-back", IconName::SkipBack, tr("Play Previous")),
    };
    button(id, ui)
        .child(icon(glyph, ui.text_muted).size(px(13.)))
        .when(!enabled, |button| button.opacity(0.35))
        .when(enabled, |button| {
            button
                .cursor_pointer()
                .hover(|style| style.bg(ui.hover))
                .tooltip(ui::tooltip(tip, None))
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    cx.stop_propagation();
                    this.skip_sound(forward, cx)
                }))
        })
}

fn toggle_button(now: &NowPlaying, ui: UiColors, cx: &mut Context<Conversation>) -> Stateful<Div> {
    let tip = if now.playing { tr("Pause") } else { tr("Play") };
    button("fg-playing-toggle", ui)
        .cursor_pointer()
        .hover(|style| style.bg(ui.hover))
        .child(match now.playing {
            true => pause_glyph(12., ui.accent_text).into_any_element(),
            false => play_glyph(26., ui.accent_text),
        })
        .tooltip(ui::tooltip(tip, None))
        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
            cx.stop_propagation();
            this.toggle_now_playing(cx)
        }))
}

/// Whose and what it is; a click shows the message.
fn title(now: &NowPlaying, ui: UiColors, cx: &mut Context<Conversation>) -> Stateful<Div> {
    let kind = match now.round {
        true => tr("video message"),
        false => tr("voice message"),
    };
    let reveal = now.message.clone();
    let who = div()
        .flex_none()
        .max_w(px(220.))
        .truncate()
        .font_weight(gpui::FontWeight::SEMIBOLD)
        .text_color(ui.foreground)
        .child(now.who.clone());
    div()
        .id("fg-playing-title")
        .flex_1()
        .min_w_0()
        .h_full()
        .flex()
        .items_center()
        .gap(px(6.))
        .overflow_hidden()
        .whitespace_nowrap()
        .cursor_pointer()
        .child(who)
        // Without a name (no header): the kind is the name already.
        .when(now.who.as_ref() != tr("Voice message"), |title| {
            title
                .child(div().flex_none().text_color(ui.text_muted).child("·"))
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .text_color(ui.text_muted)
                        .child(kind),
                )
        })
        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
            this.reveal(&reveal);
            cx.notify();
        }))
}
