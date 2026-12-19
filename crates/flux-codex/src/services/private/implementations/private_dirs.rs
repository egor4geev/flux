//! Folders readable only by the user.

use std::fs;
use std::path::Path;

/// Creates `dir` readable only by the user (an existing parent is accepted as is).
pub(in crate::services::private) fn create_private_dir(
    dir: &Path,
    allow_existing: bool,
) -> std::io::Result<()> {
    let mut builder = fs::DirBuilder::new();
    builder.recursive(allow_existing);
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder.create(dir)
}
