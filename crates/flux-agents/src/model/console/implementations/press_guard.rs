use std::collections::HashMap;
use std::hash::Hash;
use std::time::Instant;

use crate::model::cards::settled;
use crate::model::console::{Press, PressGuard, RowPresses};

impl<K> Default for PressGuard<K> {
    fn default() -> Self {
        Self {
            rows: Vec::new(),
            changed: HashMap::new(),
            moved: None,
        }
    }
}

impl<K: Copy + Eq + Hash> PressGuard<K> {
    /// Before a frame: the rows it draws.
    pub(crate) fn note(&mut self, rows: Vec<(K, RowPresses)>, now: Instant) {
        if rows == self.rows {
            return;
        }
        self.moved = Some(now);
        self.changed
            .retain(|key, _| rows.iter().any(|(row, _)| row == key));
        for (key, row) in &rows {
            if !self.row(*key).is_some_and(|drawn| drawn.same_keys(row)) {
                self.changed.insert(*key, now);
            }
        }
        self.rows = rows;
    }

    /// A row as last drawn.
    pub(crate) fn row(&self, key: K) -> Option<&RowPresses> {
        let mut rows = self.rows.iter();
        rows.find(|(row, _)| *row == key).map(|(_, row)| row)
    }

    /// Whether a press in the row means what the user has seen there.
    pub(crate) fn takes(&self, key: K, press: Press, now: Instant) -> bool {
        let since = match press {
            Press::Key => self.changed.get(&key).copied(),
            Press::Click => self.moved,
        };
        since.is_some() && settled(since, now)
    }

    /// Whether an answer to `request` counts: it is the question the row was drawn with, and the
    /// session still waits for it first (`waits`).
    pub(crate) fn answers(
        &self,
        key: K,
        request: &str,
        waits: Option<&str>,
        press: Press,
        now: Instant,
    ) -> bool {
        let drawn = self.row(key).and_then(|row| row.asks.as_ref());
        drawn.is_some_and(|(drawn, _)| drawn == request)
            && waits == Some(request)
            && self.takes(key, press, now)
    }
}

impl RowPresses {
    /// Whether the number keys mean the same.
    fn same_keys(&self, other: &Self) -> bool {
        self.asks == other.asks && self.strips == other.strips
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;
    use crate::api::{LiveRunAction, LiveRunId};

    const MOMENT: Duration = Duration::from_millis(100);
    const LATER: Duration = Duration::from_secs(1);

    fn row(asks: Option<&str>, strips: &[u64]) -> RowPresses {
        RowPresses {
            asks: asks.map(|request| (request.to_string(), 0)),
            strips: strips
                .iter()
                .map(|run| (LiveRunId::Run(*run), LiveRunAction::Stop))
                .collect(),
            scales: Vec::new(),
        }
    }

    #[test]
    fn a_strip_that_got_a_scale_moves_what_is_under_it() {
        let start = Instant::now();
        let mut guard = PressGuard::default();
        guard.note(vec![(1, row(None, &[1, 2]))], start);
        let now = start + LATER;
        let mut taller = row(None, &[1, 2]);
        taller.scales = vec![LiveRunId::Run(1)];
        guard.note(vec![(1, taller)], now);
        assert!(!guard.takes(1, Press::Click, now + MOMENT));
        assert!(guard.takes(1, Press::Click, now + LATER));
        // The digits mean what they meant.
        assert!(guard.takes(1, Press::Key, now + MOMENT));
    }

    #[test]
    fn two_answers_in_a_row_answer_one_question() {
        for press in [Press::Key, Press::Click] {
            let start = Instant::now();
            let mut guard = PressGuard::default();
            guard.note(vec![(1, row(Some("run"), &[]))], start);
            let now = start + LATER;
            assert!(guard.answers(1, "run", Some("run"), press, now));
            // The second press before the next question is drawn: the first one is no more.
            assert!(!guard.answers(1, "run", Some("launch"), press, now + MOMENT));
            // And once it is drawn: nobody has read it yet.
            guard.note(vec![(1, row(Some("launch"), &[]))], now + MOMENT);
            let second = now + 2 * MOMENT;
            assert!(!guard.answers(1, "launch", Some("launch"), press, second));
            assert!(guard.answers(1, "launch", Some("launch"), press, second + LATER));
        }
    }

    #[test]
    fn a_card_that_came_under_the_pointer_is_not_allowed_by_the_click() {
        let start = Instant::now();
        let mut guard = PressGuard::default();
        // A strip with "Stop"; the question opens over it.
        guard.note(vec![(1, row(None, &[7])), (2, row(Some("b"), &[]))], start);
        let now = start + LATER;
        assert!(guard.takes(1, Press::Click, now));
        guard.note(
            vec![(1, row(Some("a"), &[7])), (2, row(Some("b"), &[]))],
            now,
        );
        assert!(!guard.answers(1, "a", Some("a"), Press::Click, now + MOMENT));
        // The row below went down with it; its keys mean the same as before.
        assert!(!guard.answers(2, "b", Some("b"), Press::Click, now + MOMENT));
        assert!(guard.answers(2, "b", Some("b"), Press::Key, now + MOMENT));
    }

    #[test]
    fn a_digit_does_not_stop_the_next_program_when_one_is_over() {
        let start = Instant::now();
        let mut guard = PressGuard::default();
        guard.note(vec![(1, row(None, &[1, 2]))], start);
        let now = start + LATER;
        assert!(guard.takes(1, Press::Key, now));
        guard.note(vec![(1, row(None, &[2]))], now);
        for press in [Press::Key, Press::Click] {
            assert!(!guard.takes(1, press, now + MOMENT));
            assert!(guard.takes(1, press, now + LATER));
        }
        // The same frame again changes nothing.
        guard.note(vec![(1, row(None, &[2]))], now + LATER);
        assert!(guard.takes(1, Press::Key, now + LATER));
    }

    #[test]
    fn what_has_not_been_drawn_is_not_pressed() {
        let guard = PressGuard::<u8>::default();
        assert!(!guard.takes(1, Press::Click, Instant::now()));
        assert!(!guard.answers(1, "a", Some("a"), Press::Key, Instant::now()));
    }
}
