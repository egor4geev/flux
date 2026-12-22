//! How strongly a plugin's language claims a file: by name, pattern or extension.

use std::path::Path;

use crate::services::catalog::{Claim, IndexEntry, IndexLanguage};

/// The strongest claim of `language` on the file, if any.
fn claim<'a>(
    language: &'a IndexLanguage,
    file_name: &str,
    extension: Option<&str>,
) -> Option<Claim<'a>> {
    if language.file_names.iter().any(|name| name == file_name) {
        return Some(Claim::FileName);
    }
    if let Some(pattern) = language.pattern_for(file_name) {
        return Some(Claim::Pattern(pattern.chars().count(), pattern));
    }
    let extension = extension?;
    language
        .extensions
        .iter()
        .any(|known| known.eq_ignore_ascii_case(extension))
        .then_some(Claim::Extension)
}

/// The best claim of the plugin's languages on the file, with the language.
pub(in crate::services::catalog) fn best_claim<'a>(
    entry: &'a IndexEntry,
    path: &Path,
) -> Option<(Claim<'a>, &'a IndexLanguage)> {
    let file_name = path.file_name()?.to_str()?;
    let extension = path.extension().and_then(|extension| extension.to_str());
    let mut best: Option<(Claim<'a>, &'a IndexLanguage)> = None;
    for language in &entry.languages {
        if let Some(found) = claim(language, file_name, extension)
            && best.is_none_or(|(claim, _)| found > claim)
        {
            best = Some((found, language));
        }
    }
    best
}
