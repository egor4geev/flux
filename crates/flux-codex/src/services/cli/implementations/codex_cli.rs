use std::env;
use std::path::{Path, PathBuf};
use std::time::Duration;

use flux_agent::ProxyConfig;

use crate::services::cli::{
    CodexCli, find_in_path, first_non_empty_line, is_executable, parse_version_output, run_capture,
    standard_dirs,
};

/// Environment variable overriding the `codex` executable path (used in tests and UI scenarios).
pub const CODEX_PATH_ENV: &str = "FLUX_CODEX_PATH";

#[cfg(not(windows))]
const BINARY_NAMES: [&str; 1] = ["codex"];

#[cfg(windows)]
const BINARY_NAMES: [&str; 3] = ["codex.exe", "codex.cmd", "codex"];

impl CodexCli {
    /// Locates the Codex CLI executable: explicit path (settings), `FLUX_CODEX_PATH`, `PATH`,
    /// and standard per-OS install locations (macOS GUI apps launched from Finder get a minimal
    /// `PATH`).
    pub fn locate(explicit: Option<&Path>) -> Option<Self> {
        Self::locate_with_env(explicit, Some(CODEX_PATH_ENV), &BINARY_NAMES)
    }

    pub(crate) fn locate_with_env(
        explicit: Option<&Path>,
        env_override: Option<&str>,
        binary_names: &[&str],
    ) -> Option<Self> {
        if let Some(path) = explicit.filter(|path| is_executable(path)) {
            return Some(CodexCli {
                path: path.to_path_buf(),
            });
        }
        if let Some(var) = env_override
            && let Some(path) = env::var_os(var).filter(|value| !value.is_empty())
        {
            let path = PathBuf::from(path);
            if is_executable(&path) {
                return Some(CodexCli { path });
            }
        }
        for name in binary_names {
            if let Some(path) = find_in_path(name) {
                return Some(CodexCli { path });
            }
        }
        for dir in standard_dirs() {
            for name in binary_names {
                let candidate = dir.join(name);
                if is_executable(&candidate) {
                    return Some(CodexCli { path: candidate });
                }
            }
        }
        None
    }

    /// Runs `codex --version` and extracts the semver token (e.g. `"codex-cli 0.178.0"` ->
    /// `"0.178.0"`).
    pub fn version(&self, proxy: &ProxyConfig) -> Result<String, String> {
        let output = run_capture(&self.path, &["--version"], proxy, Duration::from_secs(10))?;
        let text = first_non_empty_line(&output.stdout)
            .or_else(|| first_non_empty_line(&output.stderr))
            .unwrap_or_default();
        if !output.success && text.is_empty() {
            return Err(match output.code {
                Some(code) => format!("exited with status {code}"),
                None => "stopped by the system".into(),
            });
        }
        parse_version_output(text).ok_or_else(|| "empty --version output".to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn locate_prefers_explicit_executable() {
        let dir = tempfile::tempdir().unwrap();
        let bin = dir.path().join("codex-test");
        std::fs::write(&bin, "#!/bin/sh\necho codex-cli 0.178.0\n").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&bin, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        let located = CodexCli::locate_with_env(Some(&bin), None, &[]).unwrap();
        assert_eq!(located.path, bin);
        assert!(CodexCli::locate_with_env(Some(&dir.path().join("missing")), None, &[]).is_none());
    }
}
