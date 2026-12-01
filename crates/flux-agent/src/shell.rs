//! `!` shell command runner shared by all agents.
//!
//! Commands run in the project root through the user's shell, streaming decoded UTF-8 output
//! without ANSI escape codes. Stopping a command terminates its entire process group.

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

const DRAIN: Duration = Duration::from_secs(2);
#[cfg(unix)]
const KILL_GRACE: Duration = Duration::from_secs(2);

/// Maximum characters per stream handed to an agent as shell context.
pub const OUTPUT_LIMIT: usize = 30_000;

/// Events emitted by a running `!` command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ShellEvent {
    Stdout(String),
    Stderr(String),
    Exited {
        code: Option<i32>,
        duration: Duration,
    },
}

/// Handle to a running `!` command.
#[derive(Debug, Clone)]
pub struct ShellCommand {
    group: i32,
    ended: Arc<AtomicBool>,
}

impl ShellCommand {
    #[cfg(unix)]
    pub fn stop(&self) {
        if self.ended.load(Ordering::SeqCst) || self.group <= 0 {
            return;
        }
        signal(self.group, libc::SIGTERM);
        let (group, ended) = (self.group, self.ended.clone());
        let _ = thread::Builder::new()
            .name("flux shell kill".into())
            .spawn(move || {
                thread::sleep(KILL_GRACE);
                if !ended.load(Ordering::SeqCst) {
                    signal(group, libc::SIGKILL);
                }
            });
    }

    #[cfg(windows)]
    pub fn stop(&self) {
        use flux_platform::process::Background;
        if self.ended.load(Ordering::SeqCst) || self.group <= 0 {
            return;
        }
        let _ = Command::new("taskkill")
            .args(["/T", "/F", "/PID", &self.group.to_string()])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .background()
            .status();
    }

    pub fn pid(&self) -> u32 {
        self.group as u32
    }
}

#[cfg(unix)]
fn signal(group: i32, signal: libc::c_int) {
    // SAFETY: `kill` sends a signal to the process group started by `spawn` above.
    unsafe {
        libc::kill(-group, signal);
    }
}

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

/// Incremental UTF-8 + ANSI-strip decoder for streamed command output.
#[derive(Debug, Default)]
pub struct Decoder {
    partial: Vec<u8>,
    escape: Escape,
    carriage: bool,
}

#[derive(Debug, Default, Clone, Copy, PartialEq)]
enum Escape {
    #[default]
    None,
    Start,
    Csi,
    Osc,
    OscEsc,
    Single,
}

impl Decoder {
    pub fn feed(&mut self, bytes: &[u8]) -> String {
        let mut data = std::mem::take(&mut self.partial);
        data.extend_from_slice(bytes);
        let mut text = String::with_capacity(data.len());
        let mut rest = &data[..];
        loop {
            match std::str::from_utf8(rest) {
                Ok(valid) => {
                    text.push_str(valid);
                    break;
                }
                Err(error) => {
                    let (valid, after) = rest.split_at(error.valid_up_to());
                    text.push_str(std::str::from_utf8(valid).unwrap_or_default());
                    match error.error_len() {
                        Some(len) => {
                            text.push('\u{fffd}');
                            rest = &after[len..];
                        }
                        None => {
                            self.partial = after.to_vec();
                            break;
                        }
                    }
                }
            }
        }
        self.clean(&text)
    }

    pub fn finish(&mut self) -> String {
        let mut text = String::new();
        if !self.partial.is_empty() {
            text.push('\u{fffd}');
            self.partial.clear();
        }
        if std::mem::take(&mut self.carriage) {
            text.push('\r');
        }
        text
    }

    fn clean(&mut self, text: &str) -> String {
        let mut out = String::with_capacity(text.len());
        for c in text.chars() {
            match self.escape {
                Escape::None => {}
                Escape::Start => {
                    self.escape = match c {
                        '[' => Escape::Csi,
                        ']' => Escape::Osc,
                        '(' | ')' | '*' | '+' | '#' | '%' => Escape::Single,
                        _ => Escape::None,
                    };
                    continue;
                }
                Escape::Csi => {
                    if ('\u{40}'..='\u{7e}').contains(&c) {
                        self.escape = Escape::None;
                    }
                    continue;
                }
                Escape::Osc => {
                    match c {
                        '\u{7}' => self.escape = Escape::None,
                        '\u{1b}' => self.escape = Escape::OscEsc,
                        _ => {}
                    }
                    continue;
                }
                Escape::OscEsc => {
                    self.escape = if c == '\\' { Escape::None } else { Escape::Osc };
                    continue;
                }
                Escape::Single => {
                    self.escape = Escape::None;
                    continue;
                }
            }
            if std::mem::take(&mut self.carriage) {
                if c == '\n' {
                    out.push('\n');
                    continue;
                }
                out.push('\r');
            }
            match c {
                '\u{1b}' => self.escape = Escape::Start,
                '\r' => self.carriage = true,
                '\n' | '\t' => out.push(c),
                c if c.is_control() => {}
                c => out.push(c),
            }
        }
        out
    }
}

/// Appends decoded output, rewriting the current line on a bare `\r`.
pub fn append(shown: &mut String, text: &str) {
    let mut parts = text.split('\r');
    if let Some(first) = parts.next() {
        shown.push_str(first);
    }
    for part in parts {
        let line_start = shown.rfind('\n').map_or(0, |at| at + 1);
        shown.truncate(line_start);
        shown.push_str(part);
    }
}

/// Formats a shell command and its output as plain context text (used when an agent cannot
/// receive quiet shell context without starting a turn, such as ACP agents).
pub fn format_prompt_context(
    command: &str,
    stdout: &str,
    stderr: &str,
    exit_code: Option<i32>,
) -> String {
    let mut out = format!("Ran shell command: `{command}`\n");
    if let Some(code) = exit_code {
        out.push_str(&format!("Exit code: {code}\n"));
    }
    let stdout = cut(stdout.trim_end(), OUTPUT_LIMIT);
    if !stdout.is_empty() {
        out.push_str("Stdout:\n```\n");
        out.push_str(&stdout);
        out.push_str("\n```\n");
    }
    let stderr = cut(stderr.trim_end(), OUTPUT_LIMIT);
    if !stderr.is_empty() {
        out.push_str("Stderr:\n```\n");
        out.push_str(&stderr);
        out.push_str("\n```\n");
    }
    out
}

/// Truncates `text` from the middle if it exceeds `limit` characters.
pub fn cut(text: &str, limit: usize) -> String {
    if text.chars().count() <= limit {
        return text.to_string();
    }
    let half = limit / 2;
    let head: String = text.chars().take(half).collect();
    let tail: String = text
        .chars()
        .rev()
        .take(limit - half)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    format!("{head}\n… (output truncated) …\n{tail}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decoder_strips_ansi_and_handles_cr() {
        let mut dec = Decoder::default();
        let text = dec.feed(b"\x1b[32mok\x1b[0m\r\nstep 1\rstep 2");
        let mut shown = String::new();
        append(&mut shown, &text);
        assert_eq!(shown, "ok\nstep 2");
    }
}
