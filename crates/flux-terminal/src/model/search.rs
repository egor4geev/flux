//! Which search match is current: the nearest at or above the view, and the steps up and down; what is wrong with a
//! regular expression.

use flux_base::i18n::{tr, trf};
use flux_term::{GridPoint, SearchMatch};

/// What the search says of an expression that doesn't compile, from the engine's `message` ("regex parse error:
/// unclosed group"): with the reason when the engine names one.
pub(crate) fn invalid_expression(message: &str) -> String {
    let Some(reason) = message.strip_prefix("regex parse error: ") else {
        return tr("Invalid expression").to_string();
    };
    // The beginnings of the engine's reasons that are likely to be met.
    let reason = match reason {
        _ if reason.starts_with("unclosed group") => tr("unclosed group"),
        _ if reason.starts_with("unopened group") => tr("unopened group"),
        _ if reason.starts_with("unclosed character class") => tr("unclosed character class"),
        _ if reason.starts_with("repetition operator missing") => {
            tr("repetition operator missing expression")
        }
        _ if reason.starts_with("unclosed counted repetition") => tr("unclosed counted repetition"),
        _ if reason.starts_with("invalid character class range") => {
            tr("invalid character class range")
        }
        _ if reason.starts_with("incomplete escape sequence") => tr("incomplete escape sequence"),
        _ if reason.starts_with("unrecognized escape sequence") => {
            tr("unrecognized escape sequence")
        }
        _ if reason.contains("size limit") => tr("the expression is too large"),
        reason => reason,
    };
    trf("Invalid expression: {0}", &[&reason])
}

// --- Choosing a match: matches are in reading order, from the top of the scrollback ---

/// The last match that starts at `origin` or before it; with none there, the last match of all —
/// the upward search wraps around from the oldest output to the newest.
pub(crate) fn match_at_or_above(matches: &[SearchMatch], origin: GridPoint) -> Option<usize> {
    let last = matches.len().checked_sub(1)?;
    let after = matches.partition_point(|found| found.start <= origin);
    Some(after.checked_sub(1).unwrap_or(last))
}

/// The match above (`up`: the previous one in reading order) or below the current one, wrapping
/// around.
pub(crate) fn step_index(active: usize, len: usize, up: bool) -> Option<usize> {
    if len == 0 {
        None
    } else if up {
        Some((active.min(len - 1) + len - 1) % len)
    } else {
        Some((active + 1) % len)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(line: i32, column: usize, len: usize) -> SearchMatch {
        SearchMatch {
            start: GridPoint::new(line, column),
            end: GridPoint::new(line, column + len - 1),
        }
    }

    /// Matches in the scrollback (-5), on the screen (0, 3), the newest at line 10.
    fn matches() -> Vec<SearchMatch> {
        vec![
            found(-5, 2, 3),
            found(0, 0, 3),
            found(3, 7, 3),
            found(10, 1, 3),
        ]
    }

    #[test]
    fn the_first_match_is_the_nearest_at_or_above_the_origin() {
        let matches = matches();
        // From the bottom of a view that shows lines 0..=12: the newest match.
        assert_eq!(match_at_or_above(&matches, GridPoint::new(12, 79)), Some(3));
        // A view scrolled back to the scrollback: the match above its bottom.
        assert_eq!(match_at_or_above(&matches, GridPoint::new(2, 79)), Some(1));
        // A match that starts at the origin is chosen itself (the query is being refined).
        assert_eq!(match_at_or_above(&matches, GridPoint::new(3, 7)), Some(2));
        // Nothing above the origin: wraps around to the newest.
        assert_eq!(match_at_or_above(&matches, GridPoint::new(-6, 0)), Some(3));
        assert_eq!(match_at_or_above(&[], GridPoint::new(0, 0)), None);
    }

    #[test]
    fn a_broken_expression_says_what_is_wrong() {
        assert_eq!(
            invalid_expression("regex parse error: unclosed group"),
            "Invalid expression: unclosed group"
        );
        // The engine explains some at length: the gist is enough.
        assert_eq!(
            invalid_expression(
                "regex parse error: incomplete escape sequence, reached end of pattern prematurely"
            ),
            "Invalid expression: incomplete escape sequence"
        );
        assert_eq!(
            invalid_expression("regex parse error: something new"),
            "Invalid expression: something new"
        );
        assert_eq!(
            invalid_expression("error building NFA"),
            "Invalid expression"
        );
    }

    #[test]
    fn steps_go_up_and_down_and_wrap() {
        assert_eq!(step_index(2, 4, true), Some(1));
        assert_eq!(step_index(2, 4, false), Some(3));
        // Above the oldest: the newest; below the newest: the oldest.
        assert_eq!(step_index(0, 4, true), Some(3));
        assert_eq!(step_index(3, 4, false), Some(0));
        // A stale current match past the end (the output shrank) steps from the last one.
        assert_eq!(step_index(9, 4, true), Some(2));
        assert_eq!(step_index(0, 0, true), None);
    }
}
