//! The one rule of every place where a run can be allowed but the chat, whose card scrolls: the
//! console and a phone. What is allowed there is seen there first, to the last letter.

/// Whether a run may be allowed where it is shown. `parts` is everything that decides — what runs,
/// what runs before it, what has to stop, where and with what: how much each takes and how much
/// place it has, in lines or in characters.
pub(crate) fn may_allow(parts: impl IntoIterator<Item = (usize, usize)>) -> bool {
    parts.into_iter().all(|(takes, has)| takes <= has)
}

/// The beginning of a text that isn't in sight whole, for a tooltip: so many lines and letters in
/// each, and how many lines more there are.
pub(crate) fn beginning(text: &str, lines: usize, letters: usize) -> (String, usize) {
    let clip = |line: &str| match line.char_indices().nth(letters) {
        Some((end, _)) => format!("{}…", &line[..end]),
        None => line.to_string(),
    };
    let shown: Vec<String> = text.lines().take(lines).map(clip).collect();
    (shown.join("\n"), text.lines().count().saturating_sub(lines))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_is_allowed_with_a_part_of_it_out_of_sight() {
        // The command, "Runs before it", "Will be stopped".
        assert!(may_allow([(4, 4), (1, 4), (1, 3)]));
        assert!(!may_allow([(5, 4), (1, 4), (1, 3)]));
        assert!(!may_allow([(1, 4), (5, 4), (1, 3)]));
        assert!(!may_allow([(1, 4), (1, 4), (4, 3)]));
        // A phone: one text, in characters.
        assert!(may_allow([(1000, 1000)]) && !may_allow([(1001, 1000)]));
    }

    #[test]
    fn a_long_command_says_how_much_more_there_is() {
        let long: Vec<String> = (1..=41).map(|n| format!("line {n}")).collect();
        let (shown, more) = beginning(&long.join("\n"), 20, 80);
        assert!(shown.ends_with("line 20") && more == 21);
        assert_eq!(beginning("один два", 20, 4), ("один…".into(), 0));
        assert_eq!(beginning("one", 20, 80), ("one".into(), 0));
    }
}
