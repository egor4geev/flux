use std::time::{Duration, Instant};

use crate::welcome::ui::guide::{Tour, reduce_motion};
use crate::welcome::ui::tour::{AUTOPLAY_DELAY, Tasks, progress_at, show_duration};

impl Tasks {
    /// The slide of `tour` shows: its picture goes back to the start and plays by itself a moment
    /// later.
    pub fn shown(&mut self, tour: Tour) {
        self.played.insert(tour, Instant::now() + AUTOPLAY_DELAY);
    }

    /// The task's keys were pressed: the task is done, and the picture plays from the start.
    pub fn try_task(&mut self, tour: Tour) {
        let now = Instant::now();
        self.done.insert(tour, now);
        self.played.insert(tour, now);
    }

    /// How far the picture's show is: 0 — before, 1 — over.
    pub fn progress(&self, tour: Tour) -> f32 {
        progress_at(
            self.played.get(&tour).copied(),
            show_duration(tour),
            Instant::now(),
            reduce_motion(),
        )
    }

    /// A show is about to start or is running: the window asks for the next frame.
    pub fn animating(&self) -> bool {
        let now = Instant::now();
        let reduce = reduce_motion();
        self.played.iter().any(|(tour, start)| {
            let length = if reduce {
                Duration::ZERO
            } else {
                show_duration(*tour)
            };
            // A frame past the end, so the last one is drawn at 1.
            now <= *start + length + Duration::from_millis(50)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pressing_the_keys_marks_the_task_and_replays_the_picture() {
        let mut tasks = Tasks::default();
        let before = Instant::now();
        tasks.shown(Tour::Git);
        assert!(tasks.animating());
        // Asked about a moment of its own: a busy machine may get here after the delay.
        let start = tasks.played[&Tour::Git];
        assert!(start >= before + AUTOPLAY_DELAY);
        let progress = progress_at(Some(start), show_duration(Tour::Git), before, false);
        assert_eq!(progress, 0.);
        assert!(!tasks.done.contains_key(&Tour::Git));
        tasks.try_task(Tour::Git);
        assert!(tasks.done.contains_key(&Tour::Git));
        assert!(tasks.played[&Tour::Git] <= Instant::now());
    }
}
