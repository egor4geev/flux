//! The items of the commit messages' history.

/// A history item shows the first line of a message, shortened to this many characters.
const HISTORY_ITEM_CHARS: usize = 60;

/// A history item: the message's first line, shortened.
pub(in crate::git::ui::commit::panel) fn history_label(message: &str) -> String {
    let line = message.lines().next().unwrap_or("").trim();
    if line.chars().count() <= HISTORY_ITEM_CHARS {
        return line.to_string();
    }
    let mut short: String = line.chars().take(HISTORY_ITEM_CHARS - 1).collect();
    short.push('…');
    short
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn history_items_are_first_lines() {
        assert_eq!(history_label("Fix parser\n\nLong body"), "Fix parser");
        let long = "x".repeat(80);
        assert_eq!(history_label(&long).chars().count(), HISTORY_ITEM_CHARS);
    }
}
