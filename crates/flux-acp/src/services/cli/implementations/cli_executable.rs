use std::env;
use std::path::{Path, PathBuf};
use std::time::Duration;

use flux_agent::{AgentError, ProxyConfig};

use crate::services::cli::{
    Cli, find_in_path, first_non_empty_line, is_executable, parse_models_output,
    remove_agy_brain_dir, run_capture, standard_dirs,
};

impl Cli {
    /// Locates the CLI executable: explicit path (settings), environment override, `PATH`, and
    /// standard per-OS install locations (macOS GUI apps launched from Finder get a minimal PATH).
    pub fn locate(
        explicit: Option<&Path>,
        env_override: Option<&str>,
        binary_names: &[&str],
    ) -> Option<Self> {
        if let Some(path) = explicit.filter(|path| is_executable(path)) {
            return Some(Cli {
                path: path.to_path_buf(),
            });
        }
        if let Some(var) = env_override
            && let Some(path) = env::var_os(var).filter(|value| !value.is_empty())
        {
            let path = PathBuf::from(path);
            if is_executable(&path) {
                return Some(Cli { path });
            }
        }
        for name in binary_names {
            if let Some(path) = find_in_path(name) {
                return Some(Cli { path });
            }
        }
        for dir in standard_dirs() {
            for name in binary_names {
                let candidate = dir.join(name);
                if is_executable(&candidate) {
                    return Some(Cli { path: candidate });
                }
            }
        }
        None
    }

    /// Runs `<cli> --version` and extracts the version token.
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
        if text.is_empty() {
            return Err("empty --version output".into());
        }
        // `agy --version` prints bare semver (`1.5.20`); strip any leading binary name just in case.
        let version = text
            .split_whitespace()
            .find(|tok| tok.chars().next().is_some_and(|ch| ch.is_ascii_digit()))
            .unwrap_or(text);
        Ok(version.to_string())
    }

    /// Runs `agy models` and returns `(model_id, display_name)` pairs.
    pub fn list_models(&self, proxy: &ProxyConfig) -> Result<Vec<(String, String)>, String> {
        let output = run_capture(&self.path, &["models"], proxy, Duration::from_secs(10))?;
        if !output.success {
            let err = first_non_empty_line(&output.stderr)
                .or_else(|| first_non_empty_line(&output.stdout))
                .unwrap_or("models command failed");
            return Err(err.to_string());
        }
        Ok(parse_models_output(&output.stdout))
    }

    /// Deletes a saved conversation (`agy conversations clean --yes <id>`) and removes any
    /// leftover brain directory (`~/.gemini/antigravity-cli/brain/<id>`) that `agy` leaves behind.
    pub fn delete_conversation(
        &self,
        session_id: &str,
        proxy: &ProxyConfig,
    ) -> Result<(), AgentError> {
        let output = run_capture(
            &self.path,
            &["conversations", "clean", "--yes", session_id],
            proxy,
            Duration::from_secs(15),
        )
        .map_err(AgentError::Other)?;
        if output.success {
            remove_agy_brain_dir(session_id);
            Ok(())
        } else {
            let err = first_non_empty_line(&output.stderr)
                .or_else(|| first_non_empty_line(&output.stdout))
                .unwrap_or("failed to delete conversation");
            Err(AgentError::Other(err.to_string()))
        }
    }
}
