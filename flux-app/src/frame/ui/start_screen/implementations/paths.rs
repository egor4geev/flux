use std::path::Path;

use flux_platform::paths::tilde;

/// Shortens a path in the middle to `max_chars` characters, on directory boundaries: the beginning
/// (`~` or the first directory from the root) and as many trailing components as fit, e.g.
/// "/private/…/scratchpad/wt-start". If the last component is longer than the limit, "…" and its
/// tail.
pub(crate) fn shorten_path(path: &str, max_chars: usize) -> String {
    shorten_path_with(
        path,
        max_chars,
        flux_platform::PathStyle::NATIVE.separator(),
    )
}

/// [`shorten_path`] for paths with `separator` between names (`\` on Windows: `C:\…\wt-start`).
fn shorten_path_with(path: &str, max_chars: usize, separator: char) -> String {
    let len = |text: &str| text.chars().count();
    if len(path) <= max_chars {
        return path.to_string();
    }
    let parts: Vec<&str> = path.split(separator).collect();
    let (head, rest) = match parts.as_slice() {
        ["", first, rest @ ..] => (format!("{separator}{first}"), rest),
        [first, rest @ ..] => (first.to_string(), rest),
        [] => return path.to_string(),
    };
    // "head/…/" and a tail of the last components.
    let mut budget = max_chars.saturating_sub(len(&head) + 3);
    let mut tail: Vec<&str> = Vec::new();
    for part in rest.iter().rev() {
        let cost = len(part) + usize::from(!tail.is_empty());
        if cost > budget {
            break;
        }
        budget -= cost;
        tail.push(part);
    }
    if tail.is_empty() {
        let last = parts.last().copied().unwrap_or(path);
        let keep = max_chars.saturating_sub(1);
        let skip = len(last).saturating_sub(keep);
        return format!("…{}", last.chars().skip(skip).collect::<String>());
    }
    tail.reverse();
    let separator = separator.to_string();
    format!("{head}{separator}…{separator}{}", tail.join(&separator))
}

/// The directory name; for a disk root, the whole path.
pub(crate) fn display_name(path: &Path) -> String {
    path.file_name()
        .map_or_else(|| tilde(path), |name| name.to_string_lossy().into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_paths_are_shortened_on_backslashes() {
        assert_eq!(
            shorten_path_with(r"C:\Users\me\scratchpad\deep\wt-start", 24, '\\'),
            r"C:\…\deep\wt-start"
        );
        assert_eq!(
            shorten_path_with("/private/var/scratchpad/wt-start", 24, '/'),
            "/private/…/wt-start"
        );
    }

    #[test]
    fn long_paths_are_shortened_in_the_middle() {
        // macOS paths, split on `/` whatever the system (Windows ones: the test above).
        let shorten_path = |path, max_chars| shorten_path_with(path, max_chars, '/');
        assert_eq!(shorten_path("~/dev/flux", 44), "~/dev/flux");
        let scratch = "/private/tmp/claude-501/-Users-me-dev/fc0c1149-64b3/scratchpad/wt-start";
        let short = shorten_path(scratch, 32);
        assert_eq!(short, "/private/…/scratchpad/wt-start");
        assert!(short.chars().count() <= 32);
        assert_eq!(
            shorten_path("~/dev/personal/flux-dev/playground/tree-sandbox", 32),
            "~/…/playground/tree-sandbox"
        );
        // The last component alone is longer than the limit.
        assert_eq!(shorten_path("/a/abcdefghijklmnop", 8), "…jklmnop");
        // Cyrillic is counted by characters, not bytes.
        assert_eq!(
            shorten_path("/дом/проекты/очень-длинное-имя", 12),
            "…длинное-имя"
        );
    }

    #[test]
    fn project_names_come_from_the_last_component() {
        assert_eq!(display_name(Path::new("/Users/me/dev/flux")), "flux");
        assert_eq!(display_name(Path::new("/")), "/");
    }
}
