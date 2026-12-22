/// Longer paths are shortened in the middle (the end of a path tells more); the branch after the
/// path takes its share of the line (gpui doesn't draw "…" where a flexible text is clipped).
const PATH_CHARS: usize = 44;

const MIN_PATH_CHARS: usize = 16;

/// How many characters the path gets on its line, next to the branch.
pub(in crate::project::ui::popup) fn path_budget(branch: Option<&str>) -> usize {
    match branch {
        // The branch's glyph and the gap are about four characters wide.
        Some(branch) => PATH_CHARS
            .saturating_sub(branch.chars().count() + 4)
            .max(MIN_PATH_CHARS),
        None => PATH_CHARS,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_branch_takes_its_share_of_the_path_line() {
        assert_eq!(path_budget(None), PATH_CHARS);
        assert_eq!(path_budget(Some("main")), PATH_CHARS - 8);
        assert_eq!(path_budget(Some(&"x".repeat(60))), MIN_PATH_CHARS);
    }
}
