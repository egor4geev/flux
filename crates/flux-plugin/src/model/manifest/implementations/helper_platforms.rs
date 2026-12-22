//! The platforms a helper program is built for, and this one.

/// The platforms a helper names its files by.
pub const HELPER_PLATFORMS: &[&str] = &[
    "macos-aarch64",
    "macos-x86_64",
    "windows-x86_64",
    "windows-aarch64",
];

/// The platform of this build of Flux, as [`HELPER_PLATFORMS`] names it; none — one helpers have
/// no files for.
pub fn helper_platform() -> Option<&'static str> {
    if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
        Some("macos-aarch64")
    } else if cfg!(all(target_os = "macos", target_arch = "x86_64")) {
        Some("macos-x86_64")
    } else if cfg!(all(target_os = "windows", target_arch = "x86_64")) {
        Some("windows-x86_64")
    } else if cfg!(all(target_os = "windows", target_arch = "aarch64")) {
        Some("windows-aarch64")
    } else {
        None
    }
}
