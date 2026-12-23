use ignore::overrides::Override;

/// Which files a search looks in: `*.rs, !*_test.rs`.
#[derive(Debug, Clone)]
pub struct FileMask {
    pub(in crate::services::grep) globs: Override,
}
