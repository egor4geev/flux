use std::path::Path;

use ignore::overrides::OverrideBuilder;

use crate::QueryError;
use crate::services::grep::FileMask;

impl FileMask {
    /// Globs separated by commas, as in `.gitignore`: a name fits at any depth, a path is from the
    /// project's root, `src/` is all that is in the folder, `!` leaves files out. `None` — no
    /// globs: every file fits.
    pub fn parse(text: &str) -> Result<Option<Self>, QueryError> {
        let error = |error: ignore::Error| QueryError {
            message: error.to_string(),
        };
        // The paths matched are relative already.
        let mut builder = OverrideBuilder::new("");
        for glob in text.split(',').map(str::trim) {
            if glob.trim_start_matches('!').is_empty() {
                continue;
            }
            match glob.ends_with('/') {
                true => builder.add(&format!("{glob}**")).map_err(error)?,
                false => builder.add(glob).map_err(error)?,
            };
        }
        let globs = builder.build().map_err(error)?;
        Ok((!globs.is_empty()).then_some(Self { globs }))
    }

    /// The file `relative` to the project's root fits.
    pub fn fits(&self, relative: &Path) -> bool {
        !self.globs.matched(relative, false).is_ignore()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fits(mask: &str, path: &str) -> bool {
        FileMask::parse(mask)
            .unwrap()
            .unwrap()
            .fits(Path::new(path))
    }

    #[test]
    fn globs_choose_files_and_leave_them_out() {
        assert!(fits("*.rs", "src/ui/main.rs"));
        assert!(!fits("*.rs", "Cargo.toml"));
        assert!(fits("*.rs, *.toml", "Cargo.toml"));
        assert!(!fits("*.rs, !*_test.rs", "src/a_test.rs"));
        // Only left out: the others fit.
        assert!(fits("!*.lock", "src/main.rs"));
        assert!(!fits("!*.lock", "Cargo.lock"));
        assert!(fits("src/", "src/ui/main.rs"));
        assert!(!fits("src/", "docs/main.rs"));
    }

    #[test]
    fn an_empty_mask_is_none_and_a_broken_one_an_error() {
        assert!(FileMask::parse("").unwrap().is_none());
        assert!(FileMask::parse(" , ! ").unwrap().is_none());
        assert!(!FileMask::parse("a[").unwrap_err().message.is_empty());
    }
}
