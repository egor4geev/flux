/// A message for the log: the first few hundred characters.
pub(in crate::services::client) fn abbreviate(body: &[u8]) -> String {
    truncate(&String::from_utf8_lossy(body), 600)
}

pub(in crate::services::client) fn truncate(text: &str, max_chars: usize) -> String {
    match text.char_indices().nth(max_chars) {
        Some((end, _)) => format!("{}…", &text[..end]),
        None => text.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_text_is_truncated_by_characters() {
        assert_eq!(truncate("ЯЯЯЯ", 2), "ЯЯ…");
        assert_eq!(truncate("ab", 2), "ab");
    }
}
