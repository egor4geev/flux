//! The files of a deleted conversation removed from the CLI's folder.

pub(in crate::services::cli) fn remove_agy_brain_dir(session_id: &str) {
    if !is_safe_session_dir_name(session_id) {
        return;
    }
    if let Some(home) = flux_platform::paths::home() {
        let brain_dir = home
            .join(".gemini")
            .join("antigravity-cli")
            .join("brain")
            .join(session_id);
        let _ = std::fs::remove_dir_all(brain_dir);
    }
}

fn is_safe_session_dir_name(session_id: &str) -> bool {
    !session_id.is_empty()
        && session_id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_unsafe_session_dir_names() {
        assert!(is_safe_session_dir_name(
            "feccdca7-9572-43a8-8fec-93558739d9a3"
        ));
        assert!(!is_safe_session_dir_name(""));
        assert!(!is_safe_session_dir_name(".."));
        assert!(!is_safe_session_dir_name("../other"));
        assert!(!is_safe_session_dir_name("a/b"));
        assert!(!is_safe_session_dir_name("a\\b"));
    }
}
