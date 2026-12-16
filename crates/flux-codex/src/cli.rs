//! Locating and running the OpenAI Codex CLI (`codex`).

use std::env;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use flux_agent::{InstallOption, ProxyConfig};

/// Environment variable overriding the `codex` executable path (used in tests and UI scenarios).
pub const CODEX_PATH_ENV: &str = "FLUX_CODEX_PATH";

/// Proxy environment variable names respected by Codex CLI (Rust/reqwest) and sub-tools.
const PROXY_ENV_KEYS: [&str; 6] = [
    "HTTPS_PROXY",
    "https_proxy",
    "HTTP_PROXY",
    "http_proxy",
    "ALL_PROXY",
    "all_proxy",
];

#[cfg(not(windows))]
const BINARY_NAMES: [&str; 1] = ["codex"];

#[cfg(windows)]
const BINARY_NAMES: [&str; 3] = ["codex.exe", "codex.cmd", "codex"];

/// A resolved Codex CLI executable on disk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodexCli {
    pub path: PathBuf,
}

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
            return Err(format!("exited with status {:?}", output.code));
        }
        parse_version_output(text).ok_or_else(|| "empty --version output".to_string())
    }
}

/// Platform-appropriate installation commands shown in Welcome and Settings.
pub fn install_commands() -> Vec<InstallOption> {
    #[cfg(not(windows))]
    {
        vec![
            InstallOption {
                label: "Homebrew".into(),
                command: "brew install --cask codex".into(),
            },
            InstallOption {
                label: "Native installer".into(),
                command: "curl -fsSL https://chatgpt.com/codex/install.sh | sh".into(),
            },
            InstallOption {
                label: "npm".into(),
                command: "npm install -g @openai/codex".into(),
            },
        ]
    }
    #[cfg(windows)]
    {
        vec![
            InstallOption {
                label: "Native installer".into(),
                command: "powershell -ExecutionPolicy ByPass -c \"irm https://chatgpt.com/codex/install.ps1 | iex\"".into(),
            },
            InstallOption {
                label: "npm".into(),
                command: "npm install -g @openai/codex".into(),
            },
        ]
    }
}

/// Extracts the version token from `codex --version` output.
pub fn parse_version_output(text: &str) -> Option<String> {
    let line = first_non_empty_line(text)?;
    let version = line
        .split_whitespace()
        .find(|tok| {
            let trimmed = tok.strip_prefix('v').unwrap_or(tok);
            trimmed.chars().next().is_some_and(|ch| ch.is_ascii_digit())
        })
        .map(|tok| tok.strip_prefix('v').unwrap_or(tok))
        .unwrap_or(line);
    Some(version.to_string())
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

pub(crate) fn is_proxy_key(key: &str) -> bool {
    PROXY_ENV_KEYS.contains(&key)
}

/// Captured stdout/stderr of a short-lived CLI subprocess.
pub(crate) struct CapturedOutput {
    pub success: bool,
    pub code: Option<i32>,
    pub stdout: String,
    pub stderr: String,
}

/// Runs a short-lived CLI command with `stdin(null)`, proxy environment, and a hard timeout.
/// Reads raw bytes lossily so non-UTF-8 output never stalls the child on a full pipe.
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
        let mut buf = Vec::new();
        if let Some(mut pipe) = stdout_pipe.take() {
            let _ = pipe.read_to_end(&mut buf);
        }
        String::from_utf8_lossy(&buf).into_owned()
    });
    let stderr_thread = std::thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(mut pipe) = stderr_pipe.take() {
            let _ = pipe.read_to_end(&mut buf);
        }
        String::from_utf8_lossy(&buf).into_owned()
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
                let _ = child.wait();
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

fn standard_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Some(home) = flux_platform::paths::home() {
        dirs.push(home.join(".local/bin"));
        dirs.push(home.join(".codex/bin"));
        dirs.push(home.join(".npm-global/bin"));
        #[cfg(windows)]
        {
            if let Some(local_app_data) = env::var_os("LOCALAPPDATA") {
                let base = PathBuf::from(local_app_data);
                dirs.push(base.join("Programs/codex"));
                dirs.push(base.join("codex"));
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
    fn parses_codex_version_strings() {
        assert_eq!(
            parse_version_output("codex-cli 0.178.0\n"),
            Some("0.178.0".into())
        );
        assert_eq!(parse_version_output("v0.177.4"), Some("0.177.4".into()));
        assert_eq!(
            parse_version_output("   \n0.178.0\n"),
            Some("0.178.0".into())
        );
        assert_eq!(parse_version_output("   \n"), None);
    }

    #[test]
    fn proxy_env_pairs_match_config() {
        assert!(proxy_env_pairs(&ProxyConfig::System).is_empty());
        let custom = proxy_env_pairs(&ProxyConfig::Custom("http://127.0.0.1:7890".into()));
        assert!(custom.contains(&("HTTPS_PROXY".into(), "http://127.0.0.1:7890".into())));
        assert!(custom.contains(&("ALL_PROXY".into(), "http://127.0.0.1:7890".into())));
        let direct = proxy_env_pairs(&ProxyConfig::Direct);
        assert!(direct.contains(&("HTTPS_PROXY".into(), String::new())));
        assert!(direct.contains(&("ALL_PROXY".into(), String::new())));
    }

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

    #[test]
    fn install_commands_are_non_empty() {
        let cmds = install_commands();
        assert!(!cmds.is_empty());
        assert!(
            cmds.iter()
                .all(|c| !c.label.is_empty() && !c.command.is_empty())
        );
    }
}
