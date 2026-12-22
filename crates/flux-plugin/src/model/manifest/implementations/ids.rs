//! What a plugin's and a language's ids may look like.

/// A language id: lowercase letters, digits, `-`, `_`, `+`, `#` ("c++", "c#", "objective-c").
pub fn is_valid_language_id(id: &str) -> bool {
    !id.is_empty()
        && id.chars().all(|c| {
            c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '-' | '_' | '+' | '#')
        })
}

/// `flux.todo`, `someone.hello-world`: lowercase letters and digits, words joined by `.` or `-`.
pub fn is_valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.split(['.', '-']).all(|word| {
            !word.is_empty()
                && word
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        })
}
