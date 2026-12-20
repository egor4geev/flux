pub(in crate::flows) fn is_safe_tainted_check_env_var(key: &str) -> bool {
    let upper = key.to_ascii_uppercase();
    matches!(
        upper.as_str(),
        "PATH"
            | "HOME"
            | "USER"
            | "LOGNAME"
            | "SHELL"
            | "LANG"
            | "TMPDIR"
            | "TEMP"
            | "TMP"
            | "TERM"
            | "CARGO_HOME"
            | "RUSTUP_HOME"
            | "CARGO_TARGET_DIR"
            | "SYSTEMROOT"
            | "COMSPEC"
            | "APPDATA"
            | "LOCALAPPDATA"
            | "USERPROFILE"
            | "PATHEXT"
            | "WINDIR"
            | "NODE_ENV"
    ) || upper.starts_with("LC_")
}
