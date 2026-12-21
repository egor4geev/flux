use gpui::{App, EntityId};

use crate::media::api::PlayingSource;
use crate::media::ui::now_playing::Playing;

/// The source's voice or round message plays now: the status bar's line is its; another source
/// that played stops (its bar goes).
pub fn set(source: PlayingSource, cx: &mut App) {
    let id = source.id();
    let before = cx.default_global::<Playing>().source.replace(source);
    if let Some(before) = before
        && before.id() != id
    {
        before.stop(cx);
    }
    cx.refresh_windows();
}

/// The source's voice message stopped: the line goes, if it was its.
pub fn clear(source: EntityId, cx: &mut App) {
    let playing = cx.default_global::<Playing>();
    if playing
        .source
        .as_ref()
        .is_some_and(|current| current.id() == source)
    {
        playing.source = None;
        cx.refresh_windows();
    }
}

/// The line changed (a second went by, paused, played): the windows draw it again.
pub fn refresh(cx: &mut App) {
    if cx
        .try_global::<Playing>()
        .is_some_and(|playing| playing.source.is_some())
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
