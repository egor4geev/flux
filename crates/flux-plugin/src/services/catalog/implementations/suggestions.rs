//! Plugins suggested for a file.

use std::path::Path;

use crate::services::catalog::{Claim, Index, IndexEntry, best_claim};

/// A compatible published plugin that adds a language for `path` — by file name, then by a
/// pattern of names (the longest wins), then by extension, as Flux picks a file's language; of
/// equal claims, the first plugin of the index: for a file Flux has no language for.
pub fn suggest<'a>(index: &'a Index, path: &Path) -> Option<&'a IndexEntry> {
    let mut best: Option<(Claim<'a>, &'a IndexEntry)> = None;
    for entry in index.plugins.iter().filter(|entry| entry.compatible()) {
        if let Some((found, _)) = best_claim(entry, path)
            && best.is_none_or(|(claim, _)| found > claim)
        {
            best = Some((found, entry));
        }
    }
    best.map(|(_, entry)| entry)
}

/// The kind of file a suggestion is about, as the user ignores it: the file name ("Dockerfile")
/// for a file name, the pattern (".env.*") for a pattern, "*.rs" for an extension a language
/// claims.
pub fn suggestion_kind(entry: &IndexEntry, path: &Path) -> Option<String> {
    match best_claim(entry, path)?.0 {
        Claim::FileName => Some(path.file_name()?.to_str()?.to_string()),
        Claim::Pattern(_, pattern) => Some(pattern.to_string()),
        Claim::Extension => Some(format!(
            "*.{}",
            path.extension()?.to_str()?.to_ascii_lowercase()
        )),
    }
}
