use std::time::{Duration, Instant};

use crate::welcome::ui::guide::Tour;

/// How long after a tour slide shows its picture plays by itself.
pub(in crate::welcome::ui::tour) const AUTOPLAY_DELAY: Duration = Duration::from_millis(800);

/// How long a picture's show runs: long enough to read what it types and shows — the commit's
/// message and Claude's steps take longer than a popup.
pub fn show_duration(tour: Tour) -> Duration {
    Duration::from_millis(match tour {
        Tour::Search | Tour::Windows => 1600,
        Tour::Code => 1400,
        Tour::Git | Tour::Claude => 2400,
    })
}

/// The progress at `now` of a show `length` long starting at `start`; with "Reduce motion" it
/// jumps from 0 to 1 when it starts.
pub(in crate::welcome::ui::tour) fn progress_at(
    start: Option<Instant>,
    length: Duration,
    now: Instant,
    reduce_motion: bool,
) -> f32 {
    let Some(elapsed) = start.and_then(|start| now.checked_duration_since(start)) else {
        return 0.;
    };
    if reduce_motion {
        return 1.;
    }
    (elapsed.as_secs_f32() / length.as_secs_f32()).min(1.)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_show_starts_after_its_moment_and_runs_to_the_end() {
        let start = Instant::now();
        let show = show_duration(Tour::Search);
        assert_eq!(progress_at(None, show, start, false), 0.);
        // Waiting for the show that plays by itself.
        assert_eq!(
            progress_at(Some(start + AUTOPLAY_DELAY), show, start, false),
            0.
        );
        let half = progress_at(Some(start), show, start + show / 2, false);
        assert!((half - 0.5).abs() < 0.01);
        assert_eq!(progress_at(Some(start), show, start + show * 2, false), 1.);
        // "Reduce motion": no in-between.
        assert_eq!(progress_at(Some(start), show, start + show / 4, true), 1.);
        assert_eq!(
            progress_at(Some(start + AUTOPLAY_DELAY), show, start, true),
            0.
        );
        // The pictures that type and step through more get more time.
        assert!(show_duration(Tour::Git) > show_duration(Tour::Search));
        assert!(show_duration(Tour::Claude) >= Duration::from_millis(2200));
    }
}
