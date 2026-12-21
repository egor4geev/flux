use std::cmp::Ordering;

use flux_search::FuzzyMatch;

/// The least frecency of a command in Recently Used.
pub const MIN_RECENT: f64 = 0.1;

/// How many commands Recently Used shows.
pub const RECENT_LIMIT: usize = 8;

/// The most a command's usage multiplies its match's score by, minus one: +30 %.
pub const MAX_BONUS: f64 = 0.3;

/// The match's score with its command's usage: multiplied by at most `1 + MAX_BONUS`.
pub fn boosted_score(score: u32, frecency: f64) -> f64 {
    let frecency = frecency.max(0.);
    f64::from(score) * (1. + MAX_BONUS * frecency / (frecency + 2.))
}

/// Fuzzy matches ranked with usage: by [`boosted_score`], ties in the order they came in (the
/// matcher's, which keeps the list's order among equal scores).
pub fn rank_matches(
    mut matches: Vec<FuzzyMatch>,
    frecency: impl Fn(usize) -> f64,
) -> Vec<FuzzyMatch> {
    let mut keyed: Vec<(f64, FuzzyMatch)> = matches
        .drain(..)
        .map(|found| (boosted_score(found.score, frecency(found.index)), found))
        .collect();
    keyed.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(Ordering::Equal));
    keyed.into_iter().map(|(_, found)| found).collect()
}

/// The items of Recently Used among `count` items: the indices with a frecency of at least
/// [`MIN_RECENT`], the most used first (ties — in the list's order), at most `limit`.
pub fn recent(count: usize, frecency: impl Fn(usize) -> f64, limit: usize) -> Vec<usize> {
    let mut used: Vec<(usize, f64)> = (0..count)
        .map(|index| (index, frecency(index)))
        .filter(|(_, frecency)| *frecency >= MIN_RECENT)
        .collect();
    used.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(Ordering::Equal));
    used.into_iter()
        .take(limit)
        .map(|(index, _)| index)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(index: usize, score: u32) -> FuzzyMatch {
        FuzzyMatch {
            index,
            score,
            positions: Vec::new(),
        }
    }

    fn indices(matches: &[FuzzyMatch]) -> Vec<usize> {
        matches.iter().map(|found| found.index).collect()
    }

    #[test]
    fn recently_used_are_ranked_and_limited() {
        let frecencies = [0., 2.5, MIN_RECENT / 2., 0.4, 2.5, 7., MIN_RECENT];
        let frecency = |index: usize| frecencies[index];
        // Ties stay in the list's order; below MIN_RECENT is left out.
        assert_eq!(recent(frecencies.len(), frecency, 8), [5, 1, 4, 3, 6]);
        assert_eq!(recent(frecencies.len(), frecency, 2), [5, 1]);
        assert!(recent(3, |_| 0., 8).is_empty());
    }

    #[test]
    fn usage_bonus_is_bounded() {
        assert_eq!(boosted_score(100, 0.), 100.);
        // One choice: +10 %.
        assert!((boosted_score(100, 1.) - 110.).abs() < 1e-9);
        // Never more than +30 %, however much the command is used.
        for frecency in [5., 50., 1e6, f64::MAX] {
            let boosted = boosted_score(100, frecency);
            assert!(boosted > 100. && boosted <= 130., "{frecency}: {boosted}");
        }
        assert_eq!(boosted_score(100, -3.), 100.);
    }

    #[test]
    fn a_used_command_rises_among_matches_of_the_same_quality() {
        // The matcher's order: by score, ties in the list's order.
        let matches = vec![found(0, 120), found(1, 120), found(2, 100), found(3, 60)];
        let usage = [0., 0., 0., 0.];
        assert_eq!(
            indices(&rank_matches(matches.clone(), |index| usage[index])),
            [0, 1, 2, 3]
        );
        // A tie goes to the used command.
        let usage = [0., 1., 0., 0.];
        assert_eq!(
            indices(&rank_matches(matches.clone(), |index| usage[index])),
            [1, 0, 2, 3]
        );
        // A heavily used, slightly weaker match rises above better ones…
        let usage = [0., 0., 30., 0.];
        assert_eq!(
            indices(&rank_matches(matches.clone(), |index| usage[index])),
            [2, 0, 1, 3]
        );
        // …but a poor one never beats a match more than 30 % better.
        let usage = [0., 0., 0., f64::MAX];
        assert_eq!(
            indices(&rank_matches(matches, |index| usage[index])),
            [0, 1, 2, 3]
        );
    }
}
