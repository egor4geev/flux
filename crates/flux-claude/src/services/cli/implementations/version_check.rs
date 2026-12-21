//! The CLI's version against the one the protocol was checked with.

/// The oldest version the host protocol was checked with (wiki: ADR-030, the recordings of
/// `PROTOCOL.md`). Older ones may work; the chat warns.
pub const TESTED_VERSION: &str = "2.1.285";

/// Compares dotted versions: "2.1.285" < "2.1.300".
pub fn version_at_least(version: &str, minimum: &str) -> bool {
    let parts = |text: &str| -> Vec<u32> {
        text.split(['.', '-'])
            .map(|part| part.parse().unwrap_or(0))
            .collect()
    };
    parts(version) >= parts(minimum)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_compare_by_number() {
        assert!(version_at_least("2.1.285", "2.1.285"));
        assert!(version_at_least("2.1.300", "2.1.285"));
        assert!(version_at_least("2.2.0", "2.1.285"));
        assert!(!version_at_least("2.1.99", "2.1.285"));
        assert!(!version_at_least("1.9.999", "2.1.285"));
    }
}
