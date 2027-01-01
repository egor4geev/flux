//! How the systems spell paths (part 10.9). macOS and Linux: `/` only, names compared as they are.
//! Windows: `\` (`/` is understood too), drive letters (`C:\`), shares (`\\server\share`), names
//! compared without case — `C:\Proj` and `c:\proj` are one folder — and `canonicalize` answers with
//! the `\\?\` prefix nobody else writes. The rules take the style as a value, so the Windows ones
//! are tested on any system; [`PathStyle::NATIVE`] is the one Flux runs on.

/// The path syntax of each system.
mod enums {
    pub(super) mod path_syntax;
}
/// Path syntax methods and operations on native paths.
mod implementations {
    pub(super) mod native_paths;
    mod path_syntax;
}

pub use enums::path_syntax::PathStyle;
pub use implementations::native_paths::{
    canonicalize, file_url, join_slashed, same_path, simplified,
};
