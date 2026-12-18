//! Texts: the counter, the replaced count, a query escaped for a regex.

use crate::i18n::{tr, trf, trn};

/// "3 of 17", "17 results", "No results"; if not all were found, "100000+". The terminal's search
/// bar counts the same way.
pub(crate) fn counter_label(count: usize, active: Option<usize>, truncated: bool) -> String {
    let total = if truncated {
        format!("{count}+")
    } else {
        count.to_string()
    };
    match (count, active) {
        (0, _) => tr("No results").into(),
        (_, Some(index)) => trf("{0} of {1}", &[&(index + 1), &total]),
        (_, None) if truncated => trn(count, "{n}+ result", "{n}+ results"),
        (_, None) => trn(count, "{n} result", "{n} results"),
    }
}

pub(in crate::base::ui::find_bar) fn replaced_label(count: usize) -> String {
    trn(count, "Replaced {n} occurrence", "Replaced {n} occurrences")
}

/// In regular expression mode, the selected text used as the query is searched literally.
pub(crate) fn escape_regex(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for c in text.chars() {
        if r"\.+*?()|[]{}^$#&-~".contains(c) {
            escaped.push('\\');
        }
        escaped.push(c);
    }
    escaped
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counter_texts() {
        assert_eq!(counter_label(17, Some(2), false), "3 of 17");
        assert_eq!(counter_label(17, None, false), "17 results");
        assert_eq!(counter_label(1, None, false), "1 result");
        assert_eq!(counter_label(0, None, false), "No results");
        assert_eq!(counter_label(100_000, Some(0), true), "1 of 100000+");
        assert_eq!(counter_label(100_000, None, true), "100000+ results");
        assert_eq!(replaced_label(1), "Replaced 1 occurrence");
        assert_eq!(replaced_label(3), "Replaced 3 occurrences");
    }

    #[test]
    fn regex_metacharacters_are_escaped() {
        assert_eq!(escape_regex("a.b(c)"), r"a\.b\(c\)");
        assert_eq!(escape_regex("x*y+z?"), r"x\*y\+z\?");
        assert_eq!(escape_regex("[a-z]{2}"), r"\[a\-z\]\{2\}");
        assert_eq!(escape_regex("^$|\\"), r"\^\$\|\\");
        assert_eq!(escape_regex("привет"), "привет");
    }
}
