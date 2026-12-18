//! Starting a `!` command through the user's shell and streaming its decoded output.

use std::io::{self, Read};
#[cfg(unix)]
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use futures::channel::mpsc;

use crate::services::shell::{Decoder, ShellCommand, ShellEvent};

const DRAIN: Duration = Duration::from_secs(2);

/// Default shell on this platform (`$SHELL` on Unix, PowerShell fallback on Windows).
#[cfg(unix)]
pub fn user_shell() -> String {
    std::env::var("SHELL")
        .ok()
        .filter(|shell| shell.starts_with('/'))
        .unwrap_or_else(|| "/bin/zsh".into())
}

#[cfg(windows)]
pub fn user_shell() -> String {
    "powershell.exe".into()
}

fn command_args(shell: &str, command: &str, login: bool) -> Vec<String> {
    let name = Path::new(shell)
        .file_stem()
        .and_then(|name| name.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    match name.as_str() {
        "pwsh" | "powershell" => [
            "-NoLogo",
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            command,
        ]
        .map(String::from)
        .to_vec(),
        "cmd" => ["/D", "/S", "/C", command].map(String::from).to_vec(),
        _ if login => ["-l", "-c", command].map(String::from).to_vec(),
        _ => ["-c", command].map(String::from).to_vec(),
    }
}

/// Spawns `command` in `cwd` using `shell` and returns its handle and output event stream.
pub fn spawn(
    command: &str,
    cwd: &Path,
    shell: &str,
    env: Option<&[(String, String)]>,
) -> io::Result<(ShellCommand, mpsc::UnboundedReceiver<ShellEvent>)> {
    let mut process = Command::new(shell);
    process
        .args(command_args(shell, command, env.is_none()))
        .current_dir(cwd)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(unix)]
    process.process_group(0);
    #[cfg(windows)]
    flux_platform::process::Background::background(&mut process);
    if let Some(env) = env {
        process
            .env_clear()
            .envs(env.iter().map(|(name, value)| (name, value)));
    }
    process.env("TERM", "dumb");
    let mut child = process.spawn()?;
    let started = Instant::now();
    let group = child.id() as i32;
    let ended = Arc::new(AtomicBool::new(false));
    let (events, receiver) = mpsc::unbounded();
    let (drained, drains) = std::sync::mpsc::channel();
    if let Some(stdout) = child.stdout.take() {
        read_stream(stdout, events.clone(), ShellEvent::Stdout, drained.clone());
    }
    if let Some(stderr) = child.stderr.take() {
        read_stream(stderr, events.clone(), ShellEvent::Stderr, drained.clone());
    }
    drop(drained);
    let reaped = ended.clone();
    thread::Builder::new()
        .name("flux shell wait".into())
        .spawn(move || {
            let status = child.wait();
            reaped.store(true, Ordering::SeqCst);
            let deadline = Instant::now() + DRAIN;
            for _ in 0..2 {
                let left = deadline.saturating_duration_since(Instant::now());
                if drains.recv_timeout(left).is_err() {
                    break;
                }
            }
            let code = status.ok().and_then(|status| status.code());
            let _ = events.unbounded_send(ShellEvent::Exited {
                code,
                duration: started.elapsed(),
            });
        })?;
    Ok((ShellCommand { group, ended }, receiver))
}

fn read_stream(
    mut stream: impl Read + Send + 'static,
    events: mpsc::UnboundedSender<ShellEvent>,
    event: fn(String) -> ShellEvent,
    drained: std::sync::mpsc::Sender<()>,
) {
    let _ = thread::Builder::new()
        .name("flux shell output".into())
        .spawn(move || {
            let mut decoder = Decoder::default();
            let mut buffer = [0u8; 8192];
            loop {
                match stream.read(&mut buffer) {
                    Ok(0) | Err(_) => break,
                    Ok(read) => {
                        let text = decoder.feed(&buffer[..read]);
                        if !text.is_empty() && events.unbounded_send(event(text)).is_err() {
                            break;
                        }
                    }
                }
            }
            let rest = decoder.finish();
            if !rest.is_empty() {
                let _ = events.unbounded_send(event(rest));
            }
            let _ = drained.send(());
        });
}
