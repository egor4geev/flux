use std::time::Duration;

use flux_media::MediaError;
use flux_media::voice::SPEEDS;
use gpui::{Bounds, Pixels, SharedString, px};

use crate::i18n::tr;
use crate::plugins::ui::conversation::media::VOLUME_KNOB;

/// A waveform without data: an even line this loud (of 31).
const WAVE_FLAT: u8 = 4;

/// The speed after `speed`: 1× → 1.5× → 2× → 1× (one not among them → 1×).
pub(in crate::plugins::ui::conversation::media) fn next_speed(speed: f32) -> f32 {
    SPEEDS
        .iter()
        .position(|known| (known - speed).abs() < 0.01)
        .map_or(SPEEDS[0], |at| SPEEDS[(at + 1) % SPEEDS.len()])
}

/// The part before or after `at` among `parts` (the feed's voice and round messages, top to
/// bottom); none — `at` is the first or the last, or not there.
pub(in crate::plugins::ui::conversation::media) fn step_in<'a>(
    parts: &'a [(String, usize)],
    at: (&str, usize),
    forward: bool,
) -> Option<&'a (String, usize)> {
    let index = parts
        .iter()
        .position(|(message, part)| message == at.0 && *part == at.1)?;
    match forward {
        true => parts.get(index + 1),
        false => index.checked_sub(1).and_then(|before| parts.get(before)),
    }
}

/// Where a click at `x` falls on the volume's slider: its knob's middle, a share of the rail.
pub(in crate::plugins::ui::conversation::media) fn knob_at(
    bounds: Option<Bounds<Pixels>>,
    x: Pixels,
) -> Option<f32> {
    let bounds = bounds?;
    let half = px(VOLUME_KNOB / 2.);
    let width = f32::from(bounds.size.width - half * 2.);
    (width > 0.).then(|| (f32::from(x - bounds.origin.x - half) / width).clamp(0., 1.))
}

/// Where a click at `x` falls on a waveform: a share of its width.
pub(in crate::plugins::ui::conversation::media) fn fraction_at(
    bounds: Option<Bounds<Pixels>>,
    x: Pixels,
) -> Option<f32> {
    let bounds = bounds?;
    let width = f32::from(bounds.size.width);
    (width > 0.).then(|| (f32::from(x - bounds.origin.x) / width).clamp(0., 1.))
}

/// A waveform's levels (0–31) as `bars` bars: each the loudest of the samples it covers; no data
/// — an even line.
pub(in crate::plugins::ui::conversation::media) fn resample(levels: &[u8], bars: usize) -> Vec<u8> {
    if levels.is_empty() {
        return vec![WAVE_FLAT; bars];
    }
    (0..bars)
        .map(|bar| {
            let start = bar * levels.len() / bars;
            let end = ((bar + 1) * levels.len() / bars).max(start + 1);
            levels[start..end.min(levels.len())]
                .iter()
                .copied()
                .max()
                .unwrap_or(0)
                .min(31)
        })
        .collect()
}

/// "0:07", "1:24", "1:02:03".
pub(in crate::plugins::ui::conversation::media) fn clock(time: Duration) -> String {
    let seconds = time.as_secs();
    match seconds >= 3600 {
        true => format!(
            "{}:{:02}:{:02}",
            seconds / 3600,
            seconds / 60 % 60,
            seconds % 60
        ),
        false => format!("{}:{:02}", seconds / 60, seconds % 60),
    }
}

/// What a part that can't be played says under its ▶.
pub(in crate::plugins::ui::conversation::media) fn short_error(error: &MediaError) -> SharedString {
    match error {
        MediaError::Unsupported(_) => tr("Can't be played here").into(),
        MediaError::Device(_) => tr("No sound device").into(),
        MediaError::Io(_) | MediaError::Format(_) => tr("Can't be played").into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{point, size};

    #[test]
    fn a_waveform_is_resampled_to_the_bars_that_fit() {
        assert_eq!(resample(&[], 3), vec![WAVE_FLAT; 3]);
        // Fewer bars: each the loudest of its samples.
        assert_eq!(resample(&[1, 9, 2, 3, 31, 0], 3), vec![9, 3, 31]);
        // More bars: samples repeat.
        assert_eq!(resample(&[5, 10], 4), vec![5, 5, 10, 10]);
        // Out of range values are clamped.
        assert_eq!(resample(&[40], 1), vec![31]);
    }

    #[test]
    fn the_speed_goes_round() {
        assert_eq!(next_speed(1.), 1.5);
        assert_eq!(next_speed(1.5), 2.);
        assert_eq!(next_speed(2.), 1.);
        // Not one of them (a newer app's setting): back to 1×.
        assert_eq!(next_speed(1.25), 1.);
    }

    #[test]
    fn previous_and_next_go_through_the_feeds_sounds() {
        let parts: Vec<(String, usize)> = vec![
            ("m1".into(), 0),
            ("m2".into(), 0),
            ("m2".into(), 2),
            ("m5".into(), 0),
        ];
        let at = |forward| step_in(&parts, ("m2", 0), forward).cloned();
        assert_eq!(at(true), Some(("m2".into(), 2)));
        assert_eq!(at(false), Some(("m1".into(), 0)));
        // The first has none before it, the last none after it.
        assert_eq!(step_in(&parts, ("m1", 0), false), None);
        assert_eq!(step_in(&parts, ("m5", 0), true), None);
        // One gone from the feed (deleted) has neither.
        assert_eq!(step_in(&parts, ("m3", 0), true), None);
        assert_eq!(step_in(&[], ("m1", 0), true), None);
    }

    #[test]
    fn the_volume_knob_follows_the_pointer_within_its_rail() {
        let bounds = Some(Bounds::new(
            point(px(100.), px(0.)),
            size(px(120.), px(20.)),
        ));
        let half = VOLUME_KNOB / 2.;
        assert_eq!(knob_at(bounds, px(100. + half)), Some(0.));
        assert_eq!(knob_at(bounds, px(220. - half)), Some(1.));
        assert_eq!(knob_at(bounds, px(160.)), Some(0.5));
        // Past the ends: clamped; not laid out yet: nothing.
        assert_eq!(knob_at(bounds, px(40.)), Some(0.));
        assert_eq!(knob_at(bounds, px(400.)), Some(1.));
        assert_eq!(knob_at(None, px(160.)), None);
    }

    #[test]
    fn times_read_as_a_player_shows_them() {
        assert_eq!(clock(Duration::from_secs(7)), "0:07");
        assert_eq!(clock(Duration::from_secs(84)), "1:24");
        assert_eq!(clock(Duration::from_secs(3723)), "1:02:03");
    }
}
