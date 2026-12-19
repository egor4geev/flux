//! The user's login shell environment, read once per process.

#[cfg(unix)]
use std::os::unix::process::CommandExt;
#[cfg(unix)]
use std::process::{Command, Stdio};
use std::sync::OnceLock;
#[cfg(unix)]
use std::sync::atomic::{AtomicBool, Ordering};
#[cfg(unix)]
use std::sync::{Arc, mpsc};
#[cfg(unix)]
use std::thread;
#[cfg(unix)]
use std::time::{Duration, Instant};

#[cfg(unix)]
use crate::services::host::process::{Capture, terminate};

/// How long the login shell may take to tell its environment.
#[cfg(unix)]
const SHELL_TIMEOUT: Duration = Duration::from_secs(5);

/// The `PATH` when the login shell can't tell its own.
#[cfg(unix)]
pub(in crate::services::host::process) const DEFAULT_PATH: &str =
    "/opt/homebrew/bin:/opt/homebrew/sbin:/usr/local/bin:/usr/bin:/bin:/usr/sbin:/sbin";

/// Windows gives a windowed app the user's whole environment: no `PATH` there is an empty one.
#[cfg(windows)]
pub(in crate::services::host::process) const DEFAULT_PATH: &str = "";

/// Marks the login shell's environment in its output (a profile may print its own lines).
#[cfg(unix)]
const MARK: &str = "__FLUX_LOGIN_ENV__";

/// The environment of the user's login shell, as a terminal of theirs gets it: read once per Flux
/// process — an interactive login shell first (a `.zshrc` sets `PATH` too), a non-interactive
/// one if that fails; Flux's own environment with a usual `PATH` if both do. Also what Claude's
/// `!` commands run with (part 10.2).
#[cfg(windows)]
pub fn login_env() -> &'static [(String, String)] {
    static ENV: OnceLock<Vec<(String, String)>> = OnceLock::new();
    ENV.get_or_init(|| std::env::vars().collect())
}

/// The same on macOS and Linux.
#[cfg(unix)]
pub fn login_env() -> &'static [(String, String)] {
    static ENV: OnceLock<Vec<(String, String)>> = OnceLock::new();
    ENV.get_or_init(|| {
        let shell = std::env::var("SHELL")
            .ok()
            .filter(|shell| shell.starts_with('/'))
            .unwrap_or_else(|| "/bin/zsh".into());
        shell_env(&shell, &["-i", "-l"])
            .or_else(|| shell_env(&shell, &["-l"]))
            .unwrap_or_else(|| {
                let mut env: Vec<(String, String)> = std::env::vars()
                    .filter(|(name, _)| name != "PATH")
                    .collect();
                env.push(("PATH".into(), DEFAULT_PATH.into()));
                env
            })
    })
}

/// The environment `shell` with `flags` prints, if it does within [`SHELL_TIMEOUT`].
#[cfg(unix)]
fn shell_env(shell: &str, flags: &[&str]) -> Option<Vec<(String, String)>> {
    let script = format!("printf '%s' '{MARK}'; /usr/bin/env -0; printf '%s' '{MARK}'");
    let mut child = Command::new(shell)
        .args(flags)
        .arg("-c")
        .arg(script)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .process_group(0)
        .spawn()
        .ok()?;
    let group = child.id() as i32;
    let output = Capture::start(child.stdout.take());
    let (status_tx, status_rx) = mpsc::channel();
    let ended = Arc::new(AtomicBool::new(false));
    let reaped = ended.clone();
    thread::spawn(move || {
        let status = child.wait();
        reaped.store(true, Ordering::SeqCst);
        let _ = status_tx.send(status);
    });
    if status_rx.recv_timeout(SHELL_TIMEOUT).is_err() {
        terminate(group, ended);
        return None;
    }
    let (output, _) = output.finish(Instant::now() + Duration::from_millis(500));
    parse_env(&output)
}

/// The variables between the marks of [`shell_env`]'s output; the shell's own bookkeeping
/// (`PWD`, `SHLVL`, `_`…) is left out.
#[cfg(unix)]
fn parse_env(output: &[u8]) -> Option<Vec<(String, String)>> {
    let text = String::from_utf8_lossy(output);
    let start = text.find(MARK)? + MARK.len();
    let end = start + text[start..].find(MARK)?;
    let env: Vec<(String, String)> = text[start..end]
        .split('\0')
        .filter_map(|line| line.split_once('='))
        .filter(|(name, _)| {
            !matches!(*name, "PWD" | "OLDPWD" | "SHLVL" | "_" | "") && !name.contains('\n')
        })
        .map(|(name, value)| (name.to_string(), value.to_string()))
        .collect();
    env.iter().any(|(name, _)| name == "PATH").then_some(env)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(unix)]
    #[test]
    fn the_login_environment_is_parsed_between_the_marks() {
        let output = format!(
            "Welcome!\n{MARK}PATH=/opt/homebrew/bin:/usr/bin\0HOME=/Users/me\0SHLVL=2\0X=a=b\0{MARK}"
        );
        let env = parse_env(output.as_bytes()).unwrap();
        assert_eq!(
            env,
            [
                ("PATH".to_string(), "/opt/homebrew/bin:/usr/bin".to_string()),
                ("HOME".to_string(), "/Users/me".to_string()),
                ("X".to_string(), "a=b".to_string()),
            ]
        );
        assert!(parse_env(b"no marks").is_none());
        assert!(parse_env(format!("{MARK}HOME=/x\0{MARK}").as_bytes()).is_none());
    }

    #[test]
    fn the_login_environment_has_a_path() {
        let env = login_env();
        let path = env
            .iter()
            .find(|(name, _)| name.eq_ignore_ascii_case("PATH"))
            .unwrap();
        // The system's own programs are always there.
        let system = if cfg!(windows) {
            path.1.to_ascii_lowercase().contains(r"\windows\system32")
        } else {
            path.1.contains("/usr/bin")
        };
        assert!(system, "{}", path.1);
    }
}
