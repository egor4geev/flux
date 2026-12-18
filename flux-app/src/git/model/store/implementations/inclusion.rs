use std::path::Path;

use flux_git::Hunk;

use crate::base::components::CheckState;
use crate::git::model::store::Inclusion;

/// A file's checkbox: in the commit wholly, partly (some of its hunks), or not at all.
fn hunk_key(hunk: &Hunk) -> (u32, u32) {
    (hunk.old.start, hunk.old.end)
}

impl Inclusion {
    pub fn file_included(&self, path: &Path, default: bool) -> bool {
        self.included.get(path).copied().unwrap_or(default)
    }

    /// The file's checkbox.
    pub fn state(&self, path: &Path, default: bool) -> CheckState {
        if !self.file_included(path, default) {
            CheckState::Unchecked
        } else if self
            .excluded_hunks
            .get(path)
            .is_some_and(|hunks| !hunks.is_empty())
        {
            CheckState::Partial
        } else {
            CheckState::Checked
        }
    }

    /// Checks or unchecks a whole file: its hunk choices go.
    pub fn set_file(&mut self, path: &Path, included: bool) {
        self.included.insert(path.to_path_buf(), included);
        self.excluded_hunks.remove(path);
    }

    pub fn hunk_included(&self, path: &Path, hunk: &Hunk, default: bool) -> bool {
        self.file_included(path, default)
            && !self
                .excluded_hunks
                .get(path)
                .is_some_and(|hunks| hunks.contains(&hunk_key(hunk)))
    }

    /// Checks or unchecks one hunk; `all` are the file's hunks. Including a hunk of an unchecked
    /// file includes the file with only that hunk; excluding the last included hunk unchecks the
    /// file; including the last excluded one makes it whole again.
    pub fn set_hunk(
        &mut self,
        path: &Path,
        hunk: &Hunk,
        included: bool,
        all: &[Hunk],
        default: bool,
    ) {
        let file_included = all
            .iter()
            .any(|hunk| self.hunk_included(path, hunk, default));
        let excluded = self.excluded_hunks.entry(path.to_path_buf()).or_default();
        if included && !file_included {
            excluded.extend(all.iter().map(hunk_key));
        }
        if included {
            excluded.remove(&hunk_key(hunk));
        } else {
            excluded.insert(hunk_key(hunk));
        }
        // Choices about hunks that no longer exist don't count.
        excluded.retain(|key| all.iter().any(|hunk| hunk_key(hunk) == *key));
        let none_left =
            !all.is_empty() && all.iter().all(|hunk| excluded.contains(&hunk_key(hunk)));
        let all_in = excluded.is_empty();
        if none_left {
            self.excluded_hunks.remove(path);
            self.included.insert(path.to_path_buf(), false);
        } else {
            if all_in {
                self.excluded_hunks.remove(path);
            }
            self.included.insert(path.to_path_buf(), true);
        }
    }

    /// Keeps the choices about the files `keep` says yes to.
    pub fn retain(&mut self, keep: impl Fn(&Path) -> bool) {
        self.included.retain(|path, _| keep(path));
        self.excluded_hunks.retain(|path, _| keep(path));
    }

    /// HEAD moved in a repository: its hunk keys mean other lines now.
    pub fn forget_hunks_under(&mut self, dir: &Path) {
        self.excluded_hunks.retain(|path, _| !path.starts_with(dir));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hunk(old: std::ops::Range<u32>) -> Hunk {
        Hunk {
            new: old.clone(),
            old,
        }
    }

    #[test]
    fn checkboxes_follow_files_and_hunks() {
        let file = Path::new("/p/a.rs");
        let hunks = [hunk(1..2), hunk(5..6), hunk(9..9)];
        let mut inclusion = Inclusion::default();
        // Tracked changes are in by default, untracked files are out.
        assert_eq!(inclusion.state(file, true), CheckState::Checked);
        assert_eq!(inclusion.state(file, false), CheckState::Unchecked);
        // One hunk out: partial; all out: unchecked; one back in: partial again.
        inclusion.set_hunk(file, &hunks[1], false, &hunks, true);
        assert_eq!(inclusion.state(file, true), CheckState::Partial);
        assert!(!inclusion.hunk_included(file, &hunks[1], true));
        assert!(inclusion.hunk_included(file, &hunks[0], true));
        inclusion.set_hunk(file, &hunks[0], false, &hunks, true);
        inclusion.set_hunk(file, &hunks[2], false, &hunks, true);
        assert_eq!(inclusion.state(file, true), CheckState::Unchecked);
        inclusion.set_hunk(file, &hunks[2], true, &hunks, true);
        assert_eq!(inclusion.state(file, true), CheckState::Partial);
        assert!(inclusion.hunk_included(file, &hunks[2], true));
        assert!(!inclusion.hunk_included(file, &hunks[0], true));
        // The last excluded hunk back in: the whole file.
        inclusion.set_hunk(file, &hunks[0], true, &hunks, true);
        inclusion.set_hunk(file, &hunks[1], true, &hunks, true);
        assert_eq!(inclusion.state(file, true), CheckState::Checked);
        // The file's checkbox drops the hunk choices.
        inclusion.set_hunk(file, &hunks[0], false, &hunks, true);
        inclusion.set_file(file, true);
        assert_eq!(inclusion.state(file, true), CheckState::Checked);
        // An untracked file gets in with one hunk checked.
        let new = Path::new("/p/new.rs");
        let only = [hunk(0..0)];
        inclusion.set_hunk(new, &only[0], true, &only, false);
        assert_eq!(inclusion.state(new, false), CheckState::Checked);
        // HEAD moved: hunk keys are forgotten, file choices stay.
        inclusion.set_hunk(file, &hunks[0], false, &hunks, true);
        inclusion.forget_hunks_under(Path::new("/p"));
        assert_eq!(inclusion.state(file, true), CheckState::Checked);
        inclusion.retain(|path| path != new);
        assert_eq!(inclusion.state(new, false), CheckState::Unchecked);
    }
}
