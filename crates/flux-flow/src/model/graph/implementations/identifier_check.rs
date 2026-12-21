//! Whether an identifier is safe as a file name stem (`flows/<id>.json`).

/// Checks whether a flow ID is safe to use as a filename stem (`flows/<id>.json`).
pub fn is_safe_identifier(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 128
        && !id.starts_with('.')
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_unsafe_flow_ids() {
        assert!(is_safe_identifier("autopilot_v1.0"));
        assert!(!is_safe_identifier("../escape"));
        assert!(!is_safe_identifier(".hidden"));
        assert!(!is_safe_identifier("a/b"));
        assert!(!is_safe_identifier(""));
    }
}
