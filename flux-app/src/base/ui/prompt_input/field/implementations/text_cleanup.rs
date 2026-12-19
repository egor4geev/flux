//! Pasted text cleaned up: breaks normalized, a lone break is not text.

/// Text for the field: line breaks become `\n`.
pub fn normalize(text: &str) -> String {
    text.replace("\r\n", "\n").replace('\r', "\n")
}

/// A keystroke nobody bound (↵ or ⇥ that the parent let through) arrives as text; it isn't typed.
pub(in crate::base::ui::prompt_input::field) fn is_only_breaks(text: &str) -> bool {
    !text.is_empty() && text.chars().all(|c| matches!(c, '\n' | '\r' | '\t'))
}
