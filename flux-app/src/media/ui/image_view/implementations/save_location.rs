use std::path::PathBuf;

/// Where Save As… starts: the Downloads folder when present, else the user's home folder.
pub(crate) fn default_save_directory() -> PathBuf {
    let home = std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
        .unwrap_or_default();
    let downloads = home.join("Downloads");
    if downloads.is_dir() { downloads } else { home }
}
