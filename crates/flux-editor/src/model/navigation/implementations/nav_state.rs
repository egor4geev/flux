use gpui::Task;

use crate::model::navigation::{HISTORY_LIMIT, NavState, Place};

impl NavState {
    /// Replaces the in-flight navigation request, cancelling any previous one.
    pub fn set_pending(&mut self, task: Task<()>) {
        self.pending = Some(task);
    }

    /// A jump from `from`: Back will return there; the forward branch is forgotten.
    pub fn record(&mut self, from: Place) {
        if self.back.last() != Some(&from) {
            self.back.push(from);
            if self.back.len() > HISTORY_LIMIT {
                self.back.remove(0);
            }
        }
        self.forward.clear();
    }

    /// Whether there is a place to go back to, and one to go forward to.
    pub fn ways(&self) -> (bool, bool) {
        (!self.back.is_empty(), !self.forward.is_empty())
    }

    /// The place to go back to; `current` goes to the forward list.
    pub fn back(&mut self, current: Option<Place>) -> Option<Place> {
        let place = self.back.pop()?;
        self.forward.extend(current);
        Some(place)
    }

    pub fn forward(&mut self, current: Option<Place>) -> Option<Place> {
        let place = self.forward.pop()?;
        self.back.extend(current);
        Some(place)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn place(path: &str, position: usize) -> Place {
        Place {
            path: PathBuf::from(path),
            position,
        }
    }

    #[test]
    fn back_and_forward_walk_the_jumps() {
        let mut nav = NavState::default();
        // a.rs:1 → b.rs:2 → c.rs:3
        nav.record(place("a.rs", 1));
        nav.record(place("b.rs", 2));
        assert_eq!(nav.back(Some(place("c.rs", 3))), Some(place("b.rs", 2)));
        assert_eq!(nav.back(Some(place("b.rs", 2))), Some(place("a.rs", 1)));
        assert_eq!(nav.back(Some(place("a.rs", 1))), None);
        assert_eq!(nav.forward(Some(place("a.rs", 1))), Some(place("b.rs", 2)));
        assert_eq!(nav.forward(Some(place("b.rs", 2))), Some(place("c.rs", 3)));
        assert_eq!(nav.forward(Some(place("c.rs", 3))), None);
        assert_eq!(nav.ways(), (true, false));
    }

    #[test]
    fn a_new_jump_forgets_the_forward_branch() {
        let mut nav = NavState::default();
        nav.record(place("a.rs", 1));
        assert_eq!(nav.back(Some(place("b.rs", 2))), Some(place("a.rs", 1)));
        nav.record(place("a.rs", 1));
        assert_eq!(nav.forward(Some(place("c.rs", 3))), None);
        assert_eq!(nav.back(Some(place("c.rs", 3))), Some(place("a.rs", 1)));
    }

    #[test]
    fn repeated_places_are_kept_once_and_history_is_limited() {
        let mut nav = NavState::default();
        nav.record(place("a.rs", 1));
        nav.record(place("a.rs", 1));
        assert_eq!(nav.back.len(), 1);
        for i in 0..HISTORY_LIMIT + 10 {
            nav.record(place("a.rs", i + 2));
        }
        assert_eq!(nav.back.len(), HISTORY_LIMIT);
        assert_eq!(nav.back.last(), Some(&place("a.rs", HISTORY_LIMIT + 11)));
    }
}
