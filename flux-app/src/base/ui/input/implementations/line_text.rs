//! Text for one line: breaks and tabs as spaces, a lone break is not text.

/// Text for a single-line field: line breaks and tabs become spaces.
pub fn single_line(text: &str) -> String {
    text.replace("\r\n", " ").replace(['\n', '\r', '\t'], " ")
}

/// An Enter or Tab press that nobody higher up intercepted arrives in the field as text; we don't
/// insert it.
pub(in crate::base::ui::input) fn is_only_breaks(text: &str) -> bool {
    !text.is_empty() && text.chars().all(|c| matches!(c, '\n' | '\r' | '\t'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn single_line_turns_breaks_and_tabs_into_spaces() {
        assert_eq!(single_line("a\r\nb\nc\rd\te"), "a b c d e");
        assert_eq!(single_line("привет"), "привет");
        assert_eq!(single_line(""), "");
    }

    #[test]
    fn lone_enter_or_tab_is_not_text() {
        assert!(is_only_breaks("\n"));
        assert!(is_only_breaks("\r\n"));
        assert!(is_only_breaks("\t"));
        assert!(!is_only_breaks(""));
        assert!(!is_only_breaks("a\n"));
        assert!(!is_only_breaks(" "));
    }
}
