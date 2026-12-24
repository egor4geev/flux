//! What the details say of a commit: the subject and the body of its message, the author's initials, who committed it,
//! how many branches have it.

use flux_git::CommitDetails;

use crate::model::log::view::format_full_time;
use flux_base::i18n::{tr, trf, trn};

/// The first line and the rest without the blank lines between them.
pub(crate) fn split_message(message: &str) -> (&str, &str) {
    match message.split_once('\n') {
        Some((subject, body)) => (subject.trim_end(), body.trim_matches('\n')),
        None => (message, ""),
    }
}

/// "Alex Frost" → "AF", "root" → "R".
pub(crate) fn initials(name: &str) -> String {
    let mut words = name.split_whitespace();
    let first = words.next().and_then(|word| word.chars().next());
    let last = words.next_back().and_then(|word| word.chars().next());
    first
        .into_iter()
        .chain(last)
        .flat_map(char::to_uppercase)
        .collect()
}

/// "Committed by Ann · Today 14:05" when somebody else did (a rebase, a patch).
pub(crate) fn committer_line(details: &CommitDetails, now: i64) -> Option<String> {
    let commit = &details.commit;
    let another =
        commit.committer != commit.author || details.committer_email != commit.author_email;
    another.then(|| {
        trf(
            "Committed by {0} · {1}",
            &[
                &commit.committer,
                &format_full_time(now, commit.commit_time),
            ],
        )
    })
}

/// "In 3 branches".
pub(crate) fn branches_phrase(count: usize) -> String {
    match count {
        0 => tr("In no branch").to_string(),
        count => trn(count, "In {n} branch", "In {n} branches"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_message_has_a_subject_and_a_body() {
        assert_eq!(split_message("One"), ("One", ""));
        assert_eq!(split_message("One\n\nTwo\nThree"), ("One", "Two\nThree"));
        assert_eq!(split_message("One\r\n\n  - x"), ("One", "  - x"));
    }

    #[test]
    fn initials_are_two_letters_at_most() {
        assert_eq!(initials("Алекс Морозов"), "АМ");
        assert_eq!(initials("Anna Maria von Berg"), "AB");
        assert_eq!(initials("root"), "R");
        assert_eq!(initials("  "), "");
    }

    #[test]
    fn branches_are_counted() {
        assert_eq!(branches_phrase(0), tr("In no branch"));
        assert_eq!(
            branches_phrase(3),
            trn(3, "In {n} branch", "In {n} branches")
        );
        assert_ne!(branches_phrase(1), branches_phrase(3));
    }
}
