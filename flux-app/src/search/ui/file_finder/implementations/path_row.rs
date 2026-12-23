use flux_search::PathMatch;

use crate::search::ui::file_finder::PathRow;

impl PathRow {
    /// `PathMatch` positions are `char` indices into the whole relative path `dir/name`.
    pub(in crate::search::ui::file_finder) fn new(found: &PathMatch) -> Self {
        Self::split(&found.path, &found.positions)
    }

    /// A file that wasn't looked for: nothing in its path is matched.
    pub(in crate::search::ui::file_finder) fn plain(path: &str) -> Self {
        Self::split(path, &[])
    }

    fn split(path: &str, positions: &[usize]) -> Self {
        let (dir, name) = match path.rfind('/') {
            Some(slash) => (&path[..slash], &path[slash + 1..]),
            None => ("", path),
        };
        let dir_chars = dir.chars().count();
        let name_start = path.chars().count() - name.chars().count();
        Self {
            name: name.to_string(),
            name_positions: positions
                .iter()
                .filter_map(|&p| p.checked_sub(name_start))
                .collect(),
            // Shown in the system's separators (one character for one: the positions hold).
            dir: flux_platform::PathStyle::NATIVE.native(dir).into_owned(),
            dir_positions: positions
                .iter()
                .copied()
                .filter(|&p| p < dir_chars)
                .collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(path: &str, positions: &[usize]) -> PathRow {
        PathRow::new(&PathMatch {
            path: path.into(),
            positions: positions.to_vec(),
        })
    }

    #[test]
    fn path_splits_into_name_and_directory() {
        let got = row("flux-app/src/editor.rs", &[0, 9, 13, 14]);
        assert_eq!(got.name, "editor.rs");
        // The directory in the system's separators.
        let dir = if cfg!(windows) {
            r"flux-app\src"
        } else {
            "flux-app/src"
        };
        assert_eq!(got.dir, dir);
        // 13, 14 are "ed" in the name (the name starts at the 13th character); 0 and 9 are in the
        // directory.
        assert_eq!(got.name_positions, vec![0, 1]);
        assert_eq!(got.dir_positions, vec![0, 9]);
    }

    #[test]
    fn file_in_root_has_no_directory() {
        let got = row("Cargo.toml", &[0, 6]);
        assert_eq!(got.name, "Cargo.toml");
        assert_eq!(got.dir, "");
        assert_eq!(got.name_positions, vec![0, 6]);
        assert!(got.dir_positions.is_empty());
    }

    #[test]
    fn slash_position_belongs_to_neither_part() {
        // "a/b": position 1 is the `/` itself.
        let got = row("a/b", &[1]);
        assert!(got.name_positions.is_empty());
        assert!(got.dir_positions.is_empty());
    }

    #[test]
    fn positions_are_chars_in_non_ascii_paths() {
        // "заметки/план.md": the name starts at the 8th character.
        let got = row("заметки/план.md", &[0, 8, 9]);
        assert_eq!(got.name, "план.md");
        assert_eq!(got.dir, "заметки");
        assert_eq!(got.name_positions, vec![0, 1]);
        assert_eq!(got.dir_positions, vec![0]);
    }
}
