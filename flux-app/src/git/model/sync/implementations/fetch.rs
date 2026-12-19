//! The lines of a fetch's report.

use flux_git::FetchResult;

use crate::i18n::{trf, trn};

/// What a fetch brought, line by line: "origin/main: +3", "new: origin/feature/y", "gone:
/// origin/old".
pub(in crate::git) fn fetch_lines(fetched: &FetchResult) -> Vec<String> {
    let mut lines: Vec<String> = fetched
        .updated
        .iter()
        .map(|(branch, count)| {
            format!(
                "{branch}: {}",
                trn(*count as usize, "{n} new commit", "{n} new commits")
            )
        })
        .collect();
    lines.extend(
        fetched
            .new_branches
            .iter()
            .map(|branch| trf("new branch {0}", &[branch])),
    );
    lines.extend(
        fetched
            .pruned
            .iter()
            .map(|branch| trf("{0} is gone", &[branch])),
    );
    lines
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::git::model::sync::summary_body;

    #[test]
    fn fetch_results_become_lines() {
        let fetched = FetchResult {
            updated: vec![("origin/main".into(), 3)],
            new_branches: vec!["origin/feature/y".into()],
            pruned: vec!["origin/old".into()],
        };
        assert_eq!(
            fetch_lines(&fetched),
            vec![
                "origin/main: 3 new commits",
                "new branch origin/feature/y",
                "origin/old is gone",
            ]
        );
        assert!(fetch_lines(&FetchResult::default()).is_empty());
        let many: Vec<String> = (0..9).map(|n| n.to_string()).collect();
        assert!(summary_body(&many).unwrap().ends_with("and 3 more"));
    }
}
