//! What names the commits shown, for their fade in.

use std::hash::{Hash, Hasher};

/// What names the commits shown, for their fade in: one per repository, commits and file.
pub(in crate::git) fn content_key(shown: Option<&(usize, Vec<String>, Option<String>)>) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    shown.hash(&mut hasher);
    hasher.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_selection_fades_in_under_its_own_name() {
        let one = (0, vec!["c1".to_string()], None);
        let two = (0, vec!["c1".to_string(), "c2".to_string()], None);
        assert_eq!(content_key(Some(&one)), content_key(Some(&one.clone())));
        assert_ne!(content_key(Some(&one)), content_key(Some(&two)));
        assert_ne!(content_key(Some(&one)), content_key(None));
    }
}
