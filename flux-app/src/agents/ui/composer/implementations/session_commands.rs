use crate::agents::ui::composer::{RENAME, RESUME};

/// The message is `/resume` (with or without words after it).
pub(in crate::agents::ui::composer) fn is_resume(body: &str) -> bool {
    body.strip_prefix('/')
        .and_then(|rest| rest.strip_prefix(RESUME))
        .is_some_and(|rest| rest.is_empty() || rest.starts_with(char::is_whitespace))
}

/// The message is `/rename` (returns `Some("")` with no arguments, or `Some(title)` trimmed).
pub(in crate::agents::ui::composer) fn parse_rename(body: &str) -> Option<&str> {
    let rest = body.strip_prefix('/')?.strip_prefix(RENAME)?;
    if rest.is_empty() {
        Some("")
    } else if rest.starts_with(char::is_whitespace) {
        Some(rest.trim())
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resume_is_flux_s_own_command() {
        assert!(is_resume("/resume"));
        assert!(is_resume("/resume  fix login"));
        assert!(!is_resume("/resumes"));
        assert!(!is_resume("resume"));
        assert!(!is_resume("/compact"));
    }

    #[test]
    fn rename_is_flux_s_own_command() {
        assert_eq!(parse_rename("/rename"), Some(""));
        assert_eq!(parse_rename("/rename   "), Some(""));
        assert_eq!(
            parse_rename("/rename  Автоматизация 0.8.0 "),
            Some("Автоматизация 0.8.0")
        );
        assert_eq!(parse_rename("/renames"), None);
        assert_eq!(parse_rename("rename foo"), None);
        assert_eq!(parse_rename("/compact"), None);
    }
}
