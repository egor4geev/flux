use crate::model::log::view::LogScope;
use flux_base::i18n::tr;

/// What an empty log says: the repository has no commits, the file isn't in any, the selected lines aren't.
pub(crate) fn empty_history(scope: &LogScope) -> (&'static str, &'static str) {
    match scope {
        LogScope::All => (tr("No commits yet"), tr("The first one will show up here.")),
        LogScope::File { .. } => (
            tr("The file isn’t committed yet"),
            tr("Its history starts with the first commit."),
        ),
        LogScope::Lines { .. } => (
            tr("The selected lines aren’t in the last commit"),
            tr("Commit them to see where they came from."),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_history_says_its_own_words() {
        let file = LogScope::File { path: "a".into() };
        let lines = LogScope::Lines {
            path: "a".into(),
            start: 1,
            end: 2,
        };
        let titles = [LogScope::All, file, lines].map(|scope| empty_history(&scope).0);
        assert_ne!(titles[0], titles[1]);
        assert_ne!(titles[1], titles[2]);
    }
}
