//! Locating and running an ACP agent CLI (such as Antigravity CLI `agy`).

use std::env;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use flux_agent::{AgentError, ProxyConfig};

/// Environment variable overriding the `agy` executable path (used in tests and UI scenarios).
pub const AGY_PATH_ENV: &str = "FLUX_AGY_PATH";

/// Proxy environment variable names read by Go (`agy`), curl, Node, and Python.
const PROXY_ENV_KEYS: [&str; 6] = [
    "HTTPS_PROXY",
    "https_proxy",
    "HTTP_PROXY",
    "http_proxy",
    "ALL_PROXY",
    "all_proxy",
];

/// A resolved ACP CLI executable on disk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cli {
    pub path: PathBuf,
}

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
            return Err(format!("exited with status {:?}", output.code));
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

/// Applies a [`ProxyConfig`] to a [`Command`] before spawning.
pub fn apply_proxy_env(command: &mut Command, proxy: &ProxyConfig) {
    match proxy {
        ProxyConfig::System => {}
        ProxyConfig::Direct => {
            for key in PROXY_ENV_KEYS {
                command.env_remove(key);
            }
        }
        ProxyConfig::Custom(url) => {
            let url = url.trim();
            if !url.is_empty() {
                for key in PROXY_ENV_KEYS {
                    command.env(key, url);
                }
            }
        }
    }
}

/// Proxy environment pairs suitable for [`flux_agent::TerminalCommand::env`].
pub fn proxy_env_pairs(proxy: &ProxyConfig) -> Vec<(String, String)> {
    match proxy {
        ProxyConfig::System => Vec::new(),
        ProxyConfig::Direct => PROXY_ENV_KEYS
            .iter()
            .map(|key| ((*key).to_string(), String::new()))
            .collect(),
        ProxyConfig::Custom(url) => {
            let url = url.trim();
            if url.is_empty() {
                Vec::new()
            } else {
                PROXY_ENV_KEYS
                    .iter()
                    .map(|key| ((*key).to_string(), url.to_string()))
                    .collect()
            }
        }
    }
}

/// Captured stdout/stderr of a short-lived CLI subprocess.
pub(crate) struct CapturedOutput {
    pub success: bool,
    pub code: Option<i32>,
    pub stdout: String,
    pub stderr: String,
}

/// Runs a short-lived CLI command with `stdin(null)`, proxy environment, and a hard timeout.
pub(crate) fn run_capture(
    program: &Path,
    args: &[&str],
    proxy: &ProxyConfig,
    timeout: Duration,
) -> Result<CapturedOutput, String> {
    let mut command = Command::new(program);
    command
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    apply_proxy_env(&mut command, proxy);
    flux_platform::process::Background::background(&mut command);

    let mut child = command
        .spawn()
        .map_err(|err| format!("{}: {err}", program.display()))?;
    let mut stdout_pipe = child.stdout.take();
    let mut stderr_pipe = child.stderr.take();

    let stdout_thread = std::thread::spawn(move || {
        let mut buf = String::new();
        if let Some(mut pipe) = stdout_pipe.take() {
            let _ = pipe.read_to_string(&mut buf);
        }
        buf
    });
    let stderr_thread = std::thread::spawn(move || {
        let mut buf = String::new();
        if let Some(mut pipe) = stderr_pipe.take() {
            let _ = pipe.read_to_string(&mut buf);
        }
        buf
    });

    let deadline = Instant::now() + timeout;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => {
                if Instant::now() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(format!(
                        "{} {} timed out after {} s",
                        program.display(),
                        args.join(" "),
                        timeout.as_secs()
                    ));
                }
                std::thread::sleep(Duration::from_millis(25));
            }
            Err(err) => {
                let _ = child.kill();
                return Err(format!("wait failed: {err}"));
            }
        }
    };

    let stdout = stdout_thread.join().unwrap_or_default();
    let stderr = stderr_thread.join().unwrap_or_default();
    Ok(CapturedOutput {
        success: status.success(),
        code: status.code(),
        stdout,
        stderr,
    })
}

/// Parses `<modelId>\t<Display Name>` lines printed by `agy models`.
pub fn parse_models_output(output: &str) -> Vec<(String, String)> {
    let mut models = Vec::new();
    for line in output.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let (id, name) = match line.split_once('\t') {
            Some((id, name)) => (id.trim(), name.trim()),
            None => (line, line),
        };
        if !id.is_empty() && !models.iter().any(|(existing, _)| existing == id) {
            models.push((
                id.to_string(),
                if name.is_empty() {
                    id.to_string()
                } else {
                    name.to_string()
                },
            ));
        }
    }
    models
}

fn first_non_empty_line(text: &str) -> Option<&str> {
    text.lines().map(str::trim).find(|line| !line.is_empty())
}

fn is_executable(path: &Path) -> bool {
    let Ok(meta) = std::fs::metadata(path) else {
        return false;
    };
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        meta.is_file() && meta.permissions().mode() & 0o111 != 0
    }
    #[cfg(not(unix))]
    {
        meta.is_file()
    }
}

fn find_in_path(name: &str) -> Option<PathBuf> {
    let paths = env::var_os("PATH")?;
    for dir in env::split_paths(&paths) {
        let candidate = dir.join(name);
        if is_executable(&candidate) {
            return Some(candidate);
        }
    }
    None
}

fn remove_agy_brain_dir(session_id: &str) {
    if !is_safe_session_dir_name(session_id) {
        return;
    }
    if let Some(home) = flux_platform::paths::home() {
        let brain_dir = home
            .join(".gemini")
            .join("antigravity-cli")
            .join("brain")
            .join(session_id);
        let _ = std::fs::remove_dir_all(brain_dir);
    }
}

fn is_safe_session_dir_name(session_id: &str) -> bool {
    !session_id.is_empty()
        && session_id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

fn standard_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Some(home) = flux_platform::paths::home() {
        dirs.push(home.join(".local/bin"));
        dirs.push(home.join(".antigravity/bin"));
        #[cfg(windows)]
        {
            if let Some(local_app_data) = env::var_os("LOCALAPPDATA") {
                let base = PathBuf::from(local_app_data);
                dirs.push(base.join("Programs/antigravity"));
                dirs.push(base.join("antigravity"));
            }
            if let Some(app_data) = env::var_os("APPDATA") {
                dirs.push(PathBuf::from(app_data).join("npm"));
            }
        }
    }
    #[cfg(not(windows))]
    {
        dirs.push(PathBuf::from("/opt/homebrew/bin"));
        dirs.push(PathBuf::from("/usr/local/bin"));
    }
    dirs
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_agy_models_output() {
        let raw = "gemini-4-neon-high\tGemini 4 Neon (High)\n\
                   gemini-4-hydrogen-low\tGemini 4 Hydrogen (Low)\n\
                   gemini-4-neon-high\tDuplicate\n";
        let models = parse_models_output(raw);
        assert_eq!(
            models,
            vec![
                ("gemini-4-neon-high".into(), "Gemini 4 Neon (High)".into()),
                (
                    "gemini-4-hydrogen-low".into(),
                    "Gemini 4 Hydrogen (Low)".into()
                ),
            ]
        );
    }

    #[test]
    fn proxy_env_pairs_match_config() {
        assert!(proxy_env_pairs(&ProxyConfig::System).is_empty());
        let custom = proxy_env_pairs(&ProxyConfig::Custom("http://127.0.0.1:7890".into()));
        assert!(custom.contains(&("HTTPS_PROXY".into(), "http://127.0.0.1:7890".into())));
        assert!(custom.contains(&("ALL_PROXY".into(), "http://127.0.0.1:7890".into())));
        let direct = proxy_env_pairs(&ProxyConfig::Direct);
        assert!(direct.contains(&("HTTPS_PROXY".into(), String::new())));
    }

    #[test]
    fn rejects_unsafe_session_dir_names() {
        assert!(is_safe_session_dir_name(
            "feccdca7-9572-43a8-8fec-93558739d9a3"
        ));
        assert!(!is_safe_session_dir_name(""));
        assert!(!is_safe_session_dir_name(".."));
        assert!(!is_safe_session_dir_name("../other"));
        assert!(!is_safe_session_dir_name("a/b"));
        assert!(!is_safe_session_dir_name("a\\b"));
    }
}
