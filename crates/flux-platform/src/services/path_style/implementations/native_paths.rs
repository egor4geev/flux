use std::borrow::Cow;
use std::io;
use std::path::{Path, PathBuf};

use crate::services::path_style::PathStyle;
#[cfg(unix)]
use crate::services::path_style::implementations::path_syntax::URL_PATH;

/// The two paths are one file's (or folder's) on this system: on Windows `C:\Proj` and `c:\proj`
/// are; on macOS they compare as they always did, exactly.
pub fn same_path(a: &Path, b: &Path) -> bool {
    match PathStyle::NATIVE {
        PathStyle::Unix => a == b,
        style => a == b || style.same(&a.to_string_lossy(), &b.to_string_lossy()),
    }
}

/// `base` joined with a `/`-separated relative path (git's, a project-relative one) in the system's
/// separators: on Windows `C:\p` + `src/a.rs` is `C:\p\src\a.rs`, equal to the file tree's path of
/// the file (`C:\p\src/a.rs` would open the same file but compare as another).
pub fn join_slashed(base: &Path, relative: &str) -> PathBuf {
    base.join(PathStyle::NATIVE.native(relative).as_ref())
}

/// A path as Flux keeps it: on Windows [`PathStyle::simplified`]; elsewhere unchanged.
pub fn simplified(path: PathBuf) -> PathBuf {
    simplified_in(PathStyle::NATIVE, path)
}

/// [`simplified`] in `style`. A prefix cut off gives a borrowed tail of the same text: what tells
/// "unchanged" is the length, not whether the result is borrowed.
fn simplified_in(style: PathStyle, path: PathBuf) -> PathBuf {
    let simple = path.to_str().and_then(|text| match style.simplified(text) {
        Cow::Borrowed(same) if same.len() == text.len() => None,
        changed => Some(changed.into_owned()),
    });
    simple.map_or(path, PathBuf::from)
}

/// `std::fs::canonicalize` without the `\\?\` prefix on Windows: paths Flux keeps are shown to the
/// user and given to git, terminals and the CLIs it starts, which don't take it.
pub fn canonicalize(path: &Path) -> io::Result<PathBuf> {
    std::fs::canonicalize(path).map(simplified)
}

/// The `file://` URL of an absolute path ([`PathStyle::file_url`]).
#[cfg(unix)]
pub fn file_url(path: &Path) -> String {
    use std::os::unix::ffi::OsStrExt;
    // A name may be no UTF-8 at all.
    let path = percent_encoding::percent_encode(path.as_os_str().as_bytes(), URL_PATH);
    format!("file://{path}")
}

/// The `file://` URL of an absolute path ([`PathStyle::file_url`]).
///
/// Non-UTF-8 paths are not representable here; they don't occur on Windows (names are UTF-16).
#[cfg(not(unix))]
pub fn file_url(path: &Path) -> String {
    PathStyle::NATIVE.file_url(&path.to_string_lossy())
}

#[cfg(test)]
mod tests {
    use super::PathStyle::{Unix, Windows};

    #[test]
    fn canonical_paths_lose_the_verbatim_prefix() {
        use super::simplified_in;
        use std::path::PathBuf;
        let simple = |path: &str| simplified_in(Windows, PathBuf::from(path));
        assert_eq!(simple(r"\\?\C:\Users\me"), PathBuf::from(r"C:\Users\me"));
        assert_eq!(simple(r"\\?\c:\Users"), PathBuf::from(r"C:\Users"));
        assert_eq!(simple(r"\\?\UNC\srv\share"), PathBuf::from(r"\\srv\share"));
        assert_eq!(simple(r"C:\Users"), PathBuf::from(r"C:\Users"));
        assert_eq!(
            simplified_in(Unix, PathBuf::from("/Users/me")),
            PathBuf::from("/Users/me")
        );
    }
}
