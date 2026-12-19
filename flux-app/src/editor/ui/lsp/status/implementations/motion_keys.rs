//! The key of a row in motion.

use std::hash::{Hash, Hasher};

/// `value`'s hash: the key of a [`Crossfade`], a stable element id.
///
/// [`Crossfade`]: crate::editor::ui::lsp::status::structs::crossfade::Crossfade
pub(crate) fn key_of(value: impl Hash) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    value.hash(&mut hasher);
    hasher.finish()
}
