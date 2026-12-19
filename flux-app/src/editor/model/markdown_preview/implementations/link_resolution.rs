//! Links resolved against the document.

use std::path::{Path, PathBuf};

use crate::base::markdown;
use crate::editor::model::markdown_preview::Destination;

/// A link's target relative to the document's folder `dir`: a web address, `#anchor`, a file.
pub fn resolve(target: &str, dir: Option<&Path>) -> Option<Destination> {
    let target = target.trim();
    if target.is_empty() {
        return None;
    }
    if markdown::is_web_link(target) {
        return Some(Destination::Web(target.to_string()));
    }
    if let Some(anchor) = target.strip_prefix('#') {
        return Some(Destination::Anchor(anchor.to_lowercase()));
    }
    // Another scheme (`data:`, `ftp:`) or a protocol-relative address: not ours.
    let scheme = target.split_once(':').map(|(scheme, _)| scheme);
    if scheme.is_some_and(|scheme| {
        scheme.len() > 1
            && scheme
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '+')
    }) || target.starts_with("//")
    {
        return None;
    }
    let (path, anchor) = match target.split_once('#') {
        Some((path, anchor)) => (path, Some(anchor.to_lowercase())),
        None => (target, None),
    };
    let path = path.split('?').next().unwrap_or(path);
    let path = percent_decode(path);
    let path = Path::new(&path);
    let full = if path.is_absolute() {
        path.to_path_buf()
    } else {
        dir?.join(path)
    };
    Some(Destination::File(normalize(&full), anchor))
}

/// `%20` and the like in a link's path.
fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && let Some(hex) = text.get(i + 1..i + 3)
            && let Ok(byte) = u8::from_str_radix(hex, 16)
        {
            out.push(byte);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8(out).unwrap_or_else(|_| text.to_string())
}

/// `a/./b/../c` → `a/c`, without touching the disk.
fn normalize(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir => {
                out.pop();
            }
            other => out.push(other),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_resolve_against_the_document() {
        let dir = Path::new("/repo/docs");
        assert_eq!(
            resolve("https://example.com", Some(dir)),
            Some(Destination::Web("https://example.com".into()))
        );
        assert_eq!(
            resolve("#Get-Started", Some(dir)),
            Some(Destination::Anchor("get-started".into()))
        );
        assert_eq!(
            resolve("../README.md#keys", Some(dir)),
            Some(Destination::File(
                PathBuf::from("/repo/README.md"),
                Some("keys".into())
            ))
        );
        assert_eq!(
            resolve("images/my%20shot.png", Some(dir)),
            Some(Destination::File(
                PathBuf::from("/repo/docs/images/my shot.png"),
                None
            ))
        );
        assert_eq!(resolve("data:image/png;base64,xx", Some(dir)), None);
        assert_eq!(resolve("guide.md", None), None);
    }
}
