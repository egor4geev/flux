//! The file masks soft wraps are on for.

/// Whether the file `name` matches one of the masks of Settings → Editor (`*.md`, `README.*`,
/// `COMMIT_EDITMSG`): `*` — any characters, `?` — one; letter case doesn't matter.
pub fn matches_masks(masks: &[String], name: &str) -> bool {
    let name: Vec<char> = name.to_lowercase().chars().collect();
    masks.iter().any(|mask| {
        let mask: Vec<char> = mask.trim().to_lowercase().chars().collect();
        !mask.is_empty() && glob(&mask, &name)
    })
}

fn glob(mask: &[char], name: &[char]) -> bool {
    match mask.split_first() {
        None => name.is_empty(),
        Some(('*', rest)) => (0..=name.len()).any(|skip| glob(rest, &name[skip..])),
        Some(('?', rest)) => !name.is_empty() && glob(rest, &name[1..]),
        Some((c, rest)) => name.first() == Some(c) && glob(rest, &name[1..]),
    }
}

/// The masks as Settings → Editor shows them: "*.md; *.txt".
pub fn masks_text(masks: &[String]) -> String {
    masks.join("; ")
}

/// The masks typed in Settings → Editor: separated by `;` (or `,`), blanks dropped.
pub fn parse_masks(text: &str) -> Vec<String> {
    text.split([';', ','])
        .map(str::trim)
        .filter(|mask| !mask.is_empty())
        .map(String::from)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn masks_match_file_names() {
        let masks = parse_masks("*.md; *.TXT ;README.*,  COMMIT_EDITMSG;; ");
        assert_eq!(masks, ["*.md", "*.TXT", "README.*", "COMMIT_EDITMSG"]);
        assert!(matches_masks(&masks, "guide.md"));
        assert!(matches_masks(&masks, "notes.txt"));
        assert!(matches_masks(&masks, "README.rst"));
        assert!(matches_masks(&masks, "COMMIT_EDITMSG"));
        assert!(!matches_masks(&masks, "main.rs"));
        assert!(!matches_masks(&masks, "md"));
        assert!(matches_masks(&["?.c".to_string()], "a.c"));
        assert!(!matches_masks(&["?.c".to_string()], "ab.c"));
        assert_eq!(masks_text(&masks[..2]), "*.md; *.TXT");
    }
}
