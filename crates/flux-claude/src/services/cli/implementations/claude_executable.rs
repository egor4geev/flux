use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use std::{env, thread};

use flux_platform::process::Background;
use serde_json::Value;

use crate::services::cli::{
    AuthStatus, Cli, GIT_BASH_VARIABLE, ask_answer, ask_args, git_bash, search_path,
    search_path_env, windows_install_paths,
};

/// How long [`Cli::ask`] waits for the answer.
const ASK_TIMEOUT: Duration = Duration::from_secs(90);

/// Why [`Cli::ask`] gave no answer when told to stop.
pub const ASK_STOPPED: &str = "Stopped.";

impl Cli {
    /// The executable to run: `FLUX_CLAUDE_PATH` (tests and scenarios — the fake CLI), the path the
    /// user chose, then `claude` on the `PATH` and where installers put it. Flux started from the
    /// Finder has a short `PATH`, hence the list. On Windows the `PATH` is searched by `PATHEXT`
    /// (`claude.exe`, npm's `claude.cmd`), then the installers' folders ([`windows_install_paths`]).
    pub fn locate(preferred: Option<&Path>) -> Option<Cli> {
        if let Some(path) = env::var_os("FLUX_CLAUDE_PATH").filter(|path| !path.is_empty()) {
            return Some(Cli {
                path: PathBuf::from(path),
            });
        }
        if let Some(path) = preferred.filter(|path| path.is_file()) {
            return Some(Cli {
                path: path.to_path_buf(),
            });
        }
        if cfg!(windows) {
            let path = env::var_os("PATH").unwrap_or_default();
            return flux_platform::process::find_in_path("claude", &path)
                .or_else(|| {
                    let app_data = env::var_os("APPDATA").map(PathBuf::from);
                    windows_install_paths(
                        flux_platform::paths::home().as_deref(),
                        app_data.as_deref(),
                    )
                    .into_iter()
                    .find(|path| path.is_file())
                })
                .map(|path| Cli { path });
        }
        search_path()
            .into_iter()
            .map(|dir| dir.join("claude"))
            .find(|path| path.is_file())
            .map(|path| Cli { path })
    }

    /// `claude --version`: "2.1.285".
    pub fn version(&self) -> Result<String, String> {
        let output = self
            .command()
            .arg("--version")
            .output()
            .map_err(|err| format!("Can't run {}: {err}", self.path.display()))?;
        let text = String::from_utf8_lossy(&output.stdout);
        text.split_whitespace()
            .next()
            .filter(|version| version.chars().next().is_some_and(|c| c.is_ascii_digit()))
            .map(str::to_string)
            .ok_or_else(|| format!("Unexpected output of claude --version: {}", text.trim()))
    }

    /// `claude auth status` (JSON).
    pub fn auth_status(&self) -> Result<AuthStatus, String> {
        let output = self
            .command()
            .args(["auth", "status"])
            .output()
            .map_err(|err| format!("Can't run {}: {err}", self.path.display()))?;
        let value: Value = serde_json::from_slice(&output.stdout).map_err(|_| {
            format!(
                "Unexpected output of claude auth status: {}",
                String::from_utf8_lossy(&output.stdout).trim()
            )
        })?;
        Ok(AuthStatus {
            logged_in: value["loggedIn"].as_bool().unwrap_or(false),
            method: value["authMethod"].as_str().map(str::to_string),
            email: value["email"].as_str().map(str::to_string),
        })
    }

    /// The command that signs in (it opens the browser): run in a terminal, where the user sees
    /// what it asks.
    pub fn login_command(&self) -> (PathBuf, Vec<String>) {
        (self.path.clone(), vec!["auth".into(), "login".into()])
    }

    /// One question without a session (part 9.2: a commit message): `claude -p` in `cwd` with no
    /// tools and no MCP servers, nothing saved to the history; the prompt goes through stdin.
    /// Blocks — run it on a background thread. `model` — an alias ("haiku") or an id; `None` — the
    /// account's default. `stop` set — the process is killed at once (the country check blocked
    /// Claude, part «Флаг страны»): [`ASK_STOPPED`]. The answer's text, or why there is none.
    pub fn ask(
        &self,
        cwd: &Path,
        prompt: &str,
        model: Option<&str>,
        stop: &AtomicBool,
    ) -> Result<String, String> {
        let mut child = self
            .command()
            .args(ask_args(model))
            .current_dir(cwd)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|err| format!("{}: {err}", self.path.display()))?;
        // A long prompt (a diff) is written while the CLI reads; its output is read meanwhile.
        let mut stdin = child.stdin.take().expect("stdin is piped");
        let prompt = prompt.to_string();
        let writer = thread::spawn(move || stdin.write_all(prompt.as_bytes()));
        let read = |mut pipe: Box<dyn Read + Send>| {
            thread::spawn(move || {
                let mut text = String::new();
                pipe.read_to_string(&mut text).ok();
                text
            })
        };
        let stdout = read(Box::new(child.stdout.take().expect("stdout is piped")));
        let stderr = read(Box::new(child.stderr.take().expect("stderr is piped")));
        let started = Instant::now();
        let status = loop {
            match child.try_wait() {
                Ok(Some(status)) => break status,
                Ok(None) if stop.load(Ordering::Relaxed) => {
                    flux_platform::process::kill_tree(&mut child).ok();
                    child.wait().ok();
                    return Err(ASK_STOPPED.to_string());
                }
                Ok(None) if started.elapsed() > ASK_TIMEOUT => {
                    flux_platform::process::kill_tree(&mut child).ok();
                    child.wait().ok();
                    return Err(format!(
                        "Claude didn't answer in {} s.",
                        ASK_TIMEOUT.as_secs()
                    ));
                }
                Ok(None) => thread::sleep(Duration::from_millis(50)),
                Err(err) => return Err(err.to_string()),
            }
        };
        writer.join().ok();
        let stdout = stdout.join().unwrap_or_default();
        let stderr = stderr.join().unwrap_or_default();
        ask_answer(&stdout, &stderr, status.code())
    }

    /// A command for this executable with the environment a session needs.
    /// Started out of sight: on Windows a console program would open a console window.
    pub fn command(&self) -> Command {
        let mut command = Command::new(&self.path);
        command
            .stdin(Stdio::null())
            .env("PATH", search_path_env())
            // The SDK drops these from the child's environment: a debugger flag of Node would
            // break the CLI's own runtime.
            .env_remove("NODE_OPTIONS")
            .env_remove("DEBUG")
            .background();
        // The CLI on Windows looks for Git Bash only by the variable and the `git` on the `PATH`;
        // Flux also knows Git's usual folders and tells it where Git Bash is.
        if cfg!(windows)
            && let Some(bash) = git_bash()
        {
            command.env(GIT_BASH_VARIABLE, bash);
        }
        command
    }
}
