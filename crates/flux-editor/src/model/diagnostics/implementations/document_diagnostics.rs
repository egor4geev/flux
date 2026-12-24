use std::ops::Range;

use flux_core::{Assoc, ChangeSet};

use crate::model::diagnostics::{Diagnostic, Diagnostics, Severity, is_plugin_owner};

impl Diagnostics {
    /// Fresh diagnostics server `owner` published: they replace those it published before, the
    /// others stay.
    pub fn set(&mut self, owner: u64, items: Vec<Diagnostic>) {
        self.replace(owner, false, items);
    }

    /// Server `owner` answered what is wrong in the document (pull diagnostics): its answer before
    /// goes, what it published stays — rust-analyzer answers with its own analysis and publishes
    /// what `cargo check` found.
    pub fn set_pulled(&mut self, owner: u64, items: Vec<Diagnostic>) {
        self.replace(owner, true, items);
    }

    fn replace(&mut self, owner: u64, pulled: bool, items: Vec<Diagnostic>) {
        self.keep(|d| d.owner != owner || d.pulled != pulled);
        self.items
            .extend(items.into_iter().map(|d| Diagnostic { owner, pulled, ..d }));
        self.settle();
    }

    /// Those that stay, the repeated ones back among them: [`Self::settle`] comes after.
    fn keep(&mut self, stays: impl Fn(&Diagnostic) -> bool) {
        self.items.append(&mut self.repeated);
        self.items.retain(stays);
    }

    /// Puts the problems in order, each once: of one the server both published and answered
    /// (rust-analyzer: the compiler's error and its own of the same code) the published one shows,
    /// it says more.
    fn settle(&mut self) {
        self.items.sort_by_key(|d| (d.range.start, d.severity));
        let twice = |d: &Diagnostic, published: &Diagnostic| {
            !published.pulled
                && published.owner == d.owner
                && published.range == d.range
                && published.code == d.code
        };
        let repeated: Vec<bool> = self
            .items
            .iter()
            .map(|d| d.pulled && d.code.is_some() && self.items.iter().any(|p| twice(d, p)))
            .collect();
        if repeated.contains(&true) {
            let mut repeated = repeated.into_iter();
            (self.repeated, self.items) = std::mem::take(&mut self.items)
                .into_iter()
                .partition(|_| repeated.next().unwrap_or_default());
        }
        self.revision += 1;
    }

    pub fn clear(&mut self) {
        self.keep(|_| false);
        self.settle();
    }

    /// Grows with every change of the diagnostics or of their places.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// The servers' diagnostics go (the document is opened on its servers again: they publish
    /// theirs anew); the plugins' stay.
    pub fn clear_servers(&mut self) {
        self.keep(|d| is_plugin_owner(d.owner));
        self.settle();
    }

    /// Server `owner` is gone (exited, restarted): its diagnostics are stale.
    pub fn clear_owner(&mut self, owner: u64) {
        self.keep(|d| d.owner != owner);
        self.settle();
    }

    /// Shifts the diagnostics by an edit. Text typed at the edges of a range stays outside it; a
    /// range whose text is deleted becomes empty at that place (until the server publishes again).
    pub fn map(&mut self, changes: &ChangeSet) {
        if self.items.is_empty() {
            return;
        }
        self.keep(|_| true);
        #[derive(Clone, Copy)]
        enum Edge {
            Start,
            End,
            /// Both ends of an empty range.
            Point,
        }
        // `map_sorted` wants positions in order, and an end (`Before`) before a start (`After`) at
        // the same place.
        let mut edges = Vec::with_capacity(self.items.len() * 2);
        for (i, d) in self.items.iter().enumerate() {
            if d.range.is_empty() {
                edges.push((d.range.start, Assoc::After, i, Edge::Point));
            } else {
                edges.push((d.range.start, Assoc::After, i, Edge::Start));
                edges.push((d.range.end, Assoc::Before, i, Edge::End));
            }
        }
        edges.sort_by_key(|&(pos, assoc, ..)| (pos, assoc == Assoc::After));
        let mapped = changes.map_sorted(edges.iter().map(|&(pos, assoc, ..)| (pos, assoc)));
        for (&(_, _, i, edge), pos) in edges.iter().zip(mapped) {
            let range = &mut self.items[i].range;
            match edge {
                Edge::Start => range.start = pos,
                Edge::End => range.end = pos,
                Edge::Point => *range = pos..pos,
            }
        }
        for d in &mut self.items {
            d.range.end = d.range.end.max(d.range.start);
        }
        self.settle();
    }

    /// Diagnostics whose range contains `pos` (an empty range — when it starts at `pos`), most
    /// severe first: for hover.
    pub fn at(&self, pos: usize) -> Vec<&Diagnostic> {
        let mut found: Vec<&Diagnostic> = self
            .items
            .iter()
            .filter(|d| d.range.contains(&pos) || d.range.start == pos)
            .collect();
        found.sort_by_key(|d| d.severity);
        found
    }

    /// Every diagnostic, by start (Flux's tools for Claude, the context of ⌥↵).
    pub fn iter(&self) -> std::slice::Iter<'_, Diagnostic> {
        self.items.iter()
    }

    /// Diagnostics that touch `range` (an empty one — when it lies in it), in order: Fix with
    /// Claude takes those of the selection.
    pub fn in_range(&self, range: Range<usize>) -> Vec<&Diagnostic> {
        self.items
            .iter()
            .filter(|d| {
                d.range.start < range.end && d.range.end > range.start
                    || d.range.is_empty() && range.contains(&d.range.start)
            })
            .collect()
    }

    /// Errors and warnings, for the status bar.
    pub fn counts(&self) -> (usize, usize) {
        let count = |severity| self.items.iter().filter(|d| d.severity == severity).count();
        (count(Severity::Error), count(Severity::Warning))
    }

    /// Where F2 (`forward`) or Shift+F2 goes from `from`: among the errors if there are any,
    /// otherwise among warnings and infos (hints are skipped); wraps around.
    pub fn next_stop(&self, from: usize, forward: bool) -> Option<&Diagnostic> {
        let errors_only = self.items.iter().any(|d| d.severity == Severity::Error);
        let stops = || {
            self.items.iter().filter(move |d| {
                if errors_only {
                    d.severity == Severity::Error
                } else {
                    d.severity <= Severity::Info
                }
            })
        };
        if forward {
            stops()
                .find(|d| d.range.start > from)
                .or_else(|| stops().next())
        } else {
            // Of several diagnostics at one place, the first (most severe) one.
            let before = stops().rev().find(|d| d.range.start < from);
            let stop = before.or_else(|| stops().next_back())?;
            stops().find(|d| d.range.start == stop.range.start)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::diagnostics::plugin_owner;

    fn diagnostic(start: usize, end: usize, severity: Severity) -> Diagnostic {
        Diagnostic {
            range: start..end,
            severity,
            message: format!("{start}..{end}"),
            source: None,
            code: None,
            owner: 0,
            pulled: false,
        }
    }

    fn ranges(diagnostics: &Diagnostics) -> Vec<Range<usize>> {
        diagnostics.items.iter().map(|d| d.range.clone()).collect()
    }

    #[test]
    fn plugins_own_their_problems_apart_from_servers() {
        let owner = plugin_owner("someone.linter");
        assert_eq!(owner, plugin_owner("someone.linter"), "stable");
        assert_ne!(owner, plugin_owner("someone.other"));
        assert!(is_plugin_owner(owner));
        // Servers count from 0: a server's id is never a plugin's owner.
        assert!(!is_plugin_owner(0) && !is_plugin_owner(12_345));
        let mut diagnostics = Diagnostics::default();
        diagnostics.set(3, vec![diagnostic(0, 4, Severity::Error)]);
        diagnostics.set(owner, vec![diagnostic(6, 8, Severity::Warning)]);
        // A server's fresh publication leaves the plugin's problems alone.
        diagnostics.set(3, vec![diagnostic(1, 2, Severity::Error)]);
        assert_eq!(ranges(&diagnostics), vec![1..2, 6..8]);
        // Opened on its servers again: theirs go, the plugin's stay.
        diagnostics.clear_servers();
        assert_eq!(ranges(&diagnostics), vec![6..8]);
        diagnostics.clear_owner(owner);
        assert!(ranges(&diagnostics).is_empty());
    }

    #[test]
    fn a_range_takes_the_diagnostics_that_touch_it() {
        let mut diagnostics = Diagnostics::default();
        diagnostics.set(
            1,
            vec![
                diagnostic(0, 4, Severity::Error),
                diagnostic(10, 10, Severity::Warning),
                diagnostic(12, 20, Severity::Error),
                diagnostic(30, 35, Severity::Info),
            ],
        );
        let found = |range: Range<usize>| -> Vec<Range<usize>> {
            diagnostics
                .in_range(range)
                .into_iter()
                .map(|d| d.range.clone())
                .collect()
        };
        assert_eq!(found(3..12), vec![0..4, 10..10]);
        assert_eq!(found(19..31), vec![12..20, 30..35]);
        assert_eq!(found(21..29), Vec::<Range<usize>>::new());
    }

    fn change(len: usize, changes: Vec<(usize, usize, Option<&str>)>) -> ChangeSet {
        ChangeSet::from_changes(
            len,
            changes
                .into_iter()
                .map(|(from, to, text)| (from, to, text.map(str::to_string))),
        )
    }

    #[test]
    fn each_server_replaces_only_its_own_diagnostics() {
        let mut diagnostics = Diagnostics::default();
        // pyright (1) and ruff (2) report on the same document.
        diagnostics.set(1, vec![diagnostic(10, 12, Severity::Error)]);
        diagnostics.set(2, vec![diagnostic(3, 5, Severity::Warning)]);
        assert_eq!(ranges(&diagnostics), vec![3..5, 10..12]);
        assert_eq!(diagnostics.counts(), (1, 1));

        // A fresh publication from pyright keeps ruff's.
        diagnostics.set(1, vec![diagnostic(20, 21, Severity::Error)]);
        assert_eq!(ranges(&diagnostics), vec![3..5, 20..21]);
        assert_eq!(diagnostics.at(4)[0].owner, 2);

        // ruff restarted: only its diagnostics go.
        diagnostics.clear_owner(2);
        assert_eq!(ranges(&diagnostics), vec![20..21]);
    }

    #[test]
    fn an_answer_leaves_what_the_server_published() {
        let mut diagnostics = Diagnostics::default();
        // rust-analyzer: `cargo check` published an error, its own analysis answers a question.
        diagnostics.set(1, vec![diagnostic(10, 12, Severity::Error)]);
        diagnostics.set_pulled(1, vec![diagnostic(3, 5, Severity::Warning)]);
        assert_eq!(ranges(&diagnostics), vec![3..5, 10..12]);
        diagnostics.set_pulled(1, Vec::new());
        assert_eq!(ranges(&diagnostics), vec![10..12]);
        // The error is fixed: `cargo check` takes it back, the answer stays.
        diagnostics.set_pulled(1, vec![diagnostic(3, 5, Severity::Warning)]);
        diagnostics.set(1, Vec::new());
        assert_eq!(ranges(&diagnostics), vec![3..5]);
        // The server is gone: both go.
        diagnostics.set(1, vec![diagnostic(10, 12, Severity::Error)]);
        diagnostics.clear_owner(1);
        assert!(ranges(&diagnostics).is_empty());
    }

    #[test]
    fn a_problem_told_twice_shows_once() {
        let coded = |start, end, message: &str| Diagnostic {
            code: Some("E0308".into()),
            message: message.into(),
            ..diagnostic(start, end, Severity::Error)
        };
        let shown = |diagnostics: &Diagnostics| -> Vec<String> {
            diagnostics.iter().map(|d| d.message.clone()).collect()
        };
        let mut diagnostics = Diagnostics::default();
        // rust-analyzer's own analysis comes first, then `cargo check` says the same.
        diagnostics.set_pulled(1, vec![coded(10, 12, "expected u32")]);
        assert_eq!(shown(&diagnostics), ["expected u32"]);
        diagnostics.set(1, vec![coded(10, 12, "mismatched types")]);
        assert_eq!(shown(&diagnostics), ["mismatched types"]);
        assert_eq!(diagnostics.counts(), (1, 0));
        // An edit before it moves both; the next answer doesn't bring the second one.
        diagnostics.map(&change(20, vec![(0, 0, Some("ab"))]));
        assert_eq!(shown(&diagnostics), ["mismatched types"]);
        diagnostics.set_pulled(1, vec![coded(12, 14, "expected u32")]);
        assert_eq!(shown(&diagnostics), ["mismatched types"]);
        // `cargo check` starts anew and takes its errors back: the answer still stands.
        diagnostics.set(1, Vec::new());
        assert_eq!(shown(&diagnostics), ["expected u32"]);
        assert_eq!(ranges(&diagnostics), vec![12..14]);
        // The same from another server is another problem.
        diagnostics.set(2, vec![coded(12, 14, "another server")]);
        assert_eq!(diagnostics.counts(), (2, 0));
    }

    #[test]
    fn diagnostics_follow_edits() {
        let mut diagnostics = Diagnostics::default();
        diagnostics.set(
            0,
            vec![
                diagnostic(10, 13, Severity::Error),
                diagnostic(3, 6, Severity::Warning),
                diagnostic(6, 6, Severity::Info),
            ],
        );
        // Sorted by start.
        assert_eq!(ranges(&diagnostics), [3..6, 6..6, 10..13]);
        // Typing at the edges stays outside; an empty range moves with text typed at it.
        diagnostics.map(&change(20, vec![(3, 3, Some("<")), (6, 6, Some(">"))]));
        assert_eq!(ranges(&diagnostics), [4..7, 8..8, 12..15]);
        // Typing inside grows the range.
        diagnostics.map(&change(22, vec![(13, 13, Some("xy"))]));
        assert_eq!(ranges(&diagnostics), [4..7, 8..8, 12..17]);
        // Deleting the text of a range leaves an empty one in its place.
        diagnostics.map(&change(24, vec![(11, 18, None)]));
        assert_eq!(ranges(&diagnostics), [4..7, 8..8, 11..11]);
    }

    #[test]
    fn overlapping_ranges_map_independently() {
        let mut diagnostics = Diagnostics::default();
        diagnostics.set(
            0,
            vec![
                diagnostic(0, 10, Severity::Warning),
                diagnostic(2, 4, Severity::Error),
            ],
        );
        diagnostics.map(&change(12, vec![(3, 3, Some("abc"))]));
        assert_eq!(ranges(&diagnostics), [0..13, 2..7]);
    }

    #[test]
    fn diagnostics_at_a_position_most_severe_first() {
        let mut diagnostics = Diagnostics::default();
        diagnostics.set(
            0,
            vec![
                diagnostic(0, 10, Severity::Warning),
                diagnostic(2, 4, Severity::Error),
                diagnostic(6, 6, Severity::Hint),
            ],
        );
        let at =
            |pos| -> Vec<Severity> { diagnostics.at(pos).iter().map(|d| d.severity).collect() };
        assert_eq!(at(3), [Severity::Error, Severity::Warning]);
        assert_eq!(at(4), [Severity::Warning]);
        assert_eq!(at(6), [Severity::Warning, Severity::Hint]);
        assert!(at(10).is_empty());
        assert_eq!(diagnostics.counts(), (1, 1));
    }

    #[test]
    fn f2_visits_errors_first_and_wraps() {
        let mut diagnostics = Diagnostics::default();
        diagnostics.set(
            0,
            vec![
                diagnostic(5, 8, Severity::Warning),
                diagnostic(10, 12, Severity::Error),
                diagnostic(20, 22, Severity::Error),
                diagnostic(30, 31, Severity::Hint),
            ],
        );
        let next = |from| diagnostics.next_stop(from, true).map(|d| d.range.start);
        let prev = |from| diagnostics.next_stop(from, false).map(|d| d.range.start);
        // Only errors while there are any.
        assert_eq!(next(0), Some(10));
        assert_eq!(next(10), Some(20));
        assert_eq!(next(20), Some(10));
        assert_eq!(prev(20), Some(10));
        assert_eq!(prev(10), Some(20));
        assert_eq!(prev(15), Some(10));

        // Without errors: warnings and infos, never hints.
        diagnostics.set(
            0,
            vec![
                diagnostic(5, 8, Severity::Warning),
                diagnostic(9, 9, Severity::Info),
                diagnostic(30, 31, Severity::Hint),
            ],
        );
        let next = |from| diagnostics.next_stop(from, true).map(|d| d.range.start);
        assert_eq!(next(0), Some(5));
        assert_eq!(next(5), Some(9));
        assert_eq!(next(9), Some(5));

        diagnostics.set(0, vec![diagnostic(30, 31, Severity::Hint)]);
        assert_eq!(diagnostics.next_stop(0, true), None);
    }

    #[test]
    fn previous_stop_at_a_shared_start_is_the_most_severe() {
        let mut diagnostics = Diagnostics::default();
        diagnostics.set(
            0,
            vec![
                diagnostic(4, 9, Severity::Info),
                diagnostic(4, 6, Severity::Warning),
            ],
        );
        let stop = diagnostics.next_stop(10, false).unwrap();
        assert_eq!(stop.severity, Severity::Warning);
    }

    #[test]
    fn summary_has_severity_first_line_and_origin() {
        let mut d = diagnostic(0, 1, Severity::Error);
        d.message = "mismatched types\nexpected `u32`".into();
        d.source = Some("rustc".into());
        d.code = Some("E0308".into());
        assert_eq!(d.summary(), "Error: mismatched types (rustc E0308)");
        d.source = None;
        d.code = None;
        d.severity = Severity::Warning;
        assert_eq!(d.summary(), "Warning: mismatched types");
    }
}
