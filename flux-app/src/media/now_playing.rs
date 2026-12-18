//! What plays with sound across Flux (FluxGram parts 4–5): the voice message or the round video
//! message of a plugin's conversation, wherever its window is — a line in every window's status
//! bar (an icon, who, where it is; a click pauses it or goes on) — and the speed and the volume
//! of voice and round messages, kept for the whole app. The conversation holds the player and
//! draws its bar over the feed; the app keeps only a weak handle to it, so a closed conversation
//! takes its line with it. One conversation plays at a time: another one starting stops it (its
//! bar goes).

use gpui::{
    AnyElement, App, ClickEvent, Context, EntityId, Global, SharedString, WeakEntity, div,
    prelude::*, px,
};

use crate::base::components as ui;
use crate::base::icons::{IconName, icon};
use crate::base::theme::{self, Theme};
use crate::i18n::tr;
use crate::plugins::conversation::Conversation;
use crate::workspace::Workspace;

#[derive(Default)]
struct Playing {
    /// The conversation whose voice message plays (or is paused).
    conversation: Option<WeakEntity<Conversation>>,
    /// The voice and round messages' speed (1×, 1.5×, 2×); 0 — not chosen yet (1×).
    speed: f32,
    /// Their volume, the slider's place 0.0–1.0; none — not moved yet (1.0).
    volume: Option<f32>,
}

impl Global for Playing {}

/// The conversation's voice or round message plays now: the status bar's line is its; another
/// conversation that played stops (its bar goes).
pub fn set(conversation: WeakEntity<Conversation>, cx: &mut App) {
    let id = conversation.entity_id();
    let before = cx
        .default_global::<Playing>()
        .conversation
        .replace(conversation);
    if let Some(before) = before
        && before.entity_id() != id
    {
        before
            .update(cx, |conversation, cx| conversation.stop_sound(cx))
            .ok();
    }
    cx.refresh_windows();
}

/// The conversation's voice message stopped: the line goes, if it was its.
pub fn clear(conversation: EntityId, cx: &mut App) {
    let playing = cx.default_global::<Playing>();
    if playing
        .conversation
        .as_ref()
        .is_some_and(|weak| weak.entity_id() == conversation)
    {
        playing.conversation = None;
        cx.refresh_windows();
    }
}

/// The line changed (a second went by, paused, played): the windows draw it again.
pub fn refresh(cx: &mut App) {
    if cx
        .try_global::<Playing>()
        .is_some_and(|playing| playing.conversation.is_some())
    {
        cx.refresh_windows();
    }
}

/// The voice and round messages' speed.
pub fn speed(cx: &App) -> f32 {
    cx.try_global::<Playing>()
        .map(|playing| playing.speed)
        .filter(|speed| *speed > 0.)
        .unwrap_or(1.)
}

pub fn set_speed(speed: f32, cx: &mut App) {
    cx.default_global::<Playing>().speed = speed;
}

/// The voice and round messages' volume: the slider's place, 0.0–1.0.
pub fn volume(cx: &App) -> f32 {
    cx.try_global::<Playing>()
        .and_then(|playing| playing.volume)
        .unwrap_or(1.)
}

pub fn set_volume(volume: f32, cx: &mut App) {
    cx.default_global::<Playing>().volume = Some(volume.clamp(0., 1.));
}

/// The volume as the players take it (the samples' scale): [`loudness`] of the slider's place.
pub fn gain(cx: &App) -> f32 {
    loudness(volume(cx))
}

/// The ear hears loudness about as the square of the samples' scale: the slider's middle sounds
/// half as loud, not nearly as loud as its end.
fn loudness(volume: f32) -> f32 {
    let volume = volume.clamp(0., 1.);
    volume * volume
}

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_volume_slider_is_heard_evenly() {
        assert_eq!(loudness(1.), 1.);
        assert_eq!(loudness(0.), 0.);
        assert_eq!(loudness(0.5), 0.25);
        // Out of range: clamped.
        assert_eq!(loudness(1.5), 1.);
        assert_eq!(loudness(-0.2), 0.);
    }
}
