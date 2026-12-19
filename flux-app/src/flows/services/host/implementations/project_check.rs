use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use flux_platform::process::{Background as _, kill_process_group, spawn_process_group};
use serde_json::{Value, json};

use crate::flows::services::host::CANCEL_POLL;

/// Maximum bytes kept from stdout/stderr of a `ProjectCheck` command so logs and RAM stay bounded.
const MAX_CHECK_OUTPUT_BYTES: usize = 8 * 1024;

fn read_bounded_tail<R: Read>(mut reader: R, max_bytes: usize) -> String {
    let mut buf = Vec::new();
    let mut chunk = [0u8; 4096];
    loop {
        match reader.read(&mut chunk) {
            Ok(0) | Err(_) => break,
            Ok(n) => {
                buf.extend_from_slice(&chunk[..n]);
                if buf.len() > max_bytes * 2 {
                    let drop_n = buf.len() - max_bytes;
                    buf.drain(..drop_n);
                }
            }
        }
    }
    if buf.len() > max_bytes {
        let drop_n = buf.len() - max_bytes;
        buf.drain(..drop_n);
    }
    String::from_utf8_lossy(&buf).into_owned()
}

fn is_safe_tainted_check_env_var(key: &str) -> bool {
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

pub(in crate::flows::services::host) fn run_project_check(
    command: &str,
    cwd: &Path,
    cargo_target_dir: Option<&Path>,
    tainted_by_foreign_text: bool,
    timeout: Duration,
    cancel: &std::sync::atomic::AtomicBool,
) -> Result<Value, String> {
    #[cfg(unix)]
    let mut cmd = {
        let mut c = Command::new("/bin/sh");
        c.args(["-c", command]);
        c
    };
    #[cfg(windows)]
    let mut cmd = {
        use std::os::windows::process::CommandExt;
        let mut c = Command::new("cmd");
        c.arg("/C").raw_arg(command);
        c
    };
    cmd.background()
        .current_dir(cwd)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if tainted_by_foreign_text {
        // Strip ambient API keys / tokens / secrets when running build/test commands on a worktree
        // edited after reading foreign text so build scripts cannot harvest environment credentials.
        let safe_env: Vec<(std::ffi::OsString, std::ffi::OsString)> = std::env::vars_os()
            .filter(|(k, _)| k.to_str().is_some_and(is_safe_tainted_check_env_var))
            .collect();
        cmd.env_clear();
        for (k, v) in safe_env {
            cmd.env(k, v);
        }
    }
    if let Some(target_dir) = cargo_target_dir {
        cmd.env("CARGO_TARGET_DIR", target_dir);
    }

    let mut child = spawn_process_group(&mut cmd)
        .map_err(|err| format!("Failed to start check command: {err}"))?;
    let stdout = child.stdout.take();
    let stderr = child.stderr.take();
    let out_thread = std::thread::spawn(move || {
        stdout
            .map(|r| read_bounded_tail(r, MAX_CHECK_OUTPUT_BYTES))
            .unwrap_or_default()
    });
    let err_thread = std::thread::spawn(move || {
        stderr
            .map(|r| read_bounded_tail(r, MAX_CHECK_OUTPUT_BYTES))
            .unwrap_or_default()
    });

    let deadline = Instant::now() + timeout;
    let status = loop {
        if cancel.load(Ordering::SeqCst) {
            let _ = kill_process_group(&mut child);
            let _ = child.wait();
            let _ = out_thread.join();
            let _ = err_thread.join();
            return Err("Project check cancelled.".into());
        }
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => {
                if Instant::now() >= deadline {
                    let _ = kill_process_group(&mut child);
                    let _ = child.wait();
                    let _ = out_thread.join();
                    let _ = err_thread.join();
                    return Err(format!(
                        "Project check timed out after {} seconds.",
                        timeout.as_secs()
                    ));
                }
                std::thread::sleep(CANCEL_POLL);
            }
            Err(err) => {
                let _ = kill_process_group(&mut child);
                let _ = out_thread.join();
                let _ = err_thread.join();
                return Err(format!("Failed while waiting for check command: {err}"));
            }
        }
    };

    let stdout_text = out_thread.join().unwrap_or_default();
    let stderr_text = err_thread.join().unwrap_or_default();
    let exit_code = status.code().unwrap_or(-1);
    Ok(json!({
        "ok": status.success(),
        "exit_code": exit_code,
        "stdout": stdout_text,
        "stderr": stderr_text,
        "command": command,
    }))
}
