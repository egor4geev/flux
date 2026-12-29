//! Command splitting and working-directory resolution for run targets.

use std::path::{Path, PathBuf};

use crate::api::{RunConfig, RunError, RunSpec};

/// Splits a shell-quoted command line into `(program, args)`.
pub fn split_command_line(raw: &str) -> Result<(String, Vec<String>), RunError> {
    if raw.contains('\0') {
        return Err(RunError::InvalidCommandSyntax("NUL in command".into()));
    }
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(RunError::EmptyCommand);
    }
    let parts = shlex::split(trimmed)
        .ok_or_else(|| RunError::InvalidCommandSyntax("unclosed quote".into()))?;
    let mut iter = parts.into_iter();
    let program = iter.next().ok_or(RunError::EmptyCommand)?;
    if program.trim().is_empty() {
        return Err(RunError::EmptyCommand);
    }
    Ok((program, iter.collect()))
}

/// Resolves a [`RunConfig`] against `project_root` into a [`RunSpec`].
pub fn resolve_spec(config: &RunConfig, project_root: &Path) -> Result<RunSpec, RunError> {
    let (program, args) = if config.args.is_empty() {
        split_command_line(&config.command)?
    } else {
        let program = config.command.trim();
        if program.is_empty() {
            return Err(RunError::EmptyCommand);
        }
        (program.to_string(), config.args.clone())
    };
    if program.contains('\0')
        || args.iter().any(|a| a.contains('\0'))
        || config
            .env
            .iter()
            .any(|(key, value)| key.is_empty() || key.contains(['=', '\0']) || value.contains('\0'))
    {
        return Err(RunError::InvalidCommandSyntax(
            "Invalid argument or environment variable".into(),
        ));
    }
    let cwd = resolve_cwd(config.cwd.as_deref(), project_root)?;
    let pre_launch = match config
        .pre_launch
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(raw) => Some(split_command_line(raw)?),
        None => None,
    };
    Ok(RunSpec {
        program,
        args,
        cwd,
        env: config.env.clone(),
        pre_launch,
    })
}

fn resolve_cwd(raw: Option<&str>, project_root: &Path) -> Result<PathBuf, RunError> {
    let raw = raw.map(str::trim).unwrap_or_default();
    let root = std::path::absolute(project_root)
        .map_err(|e| RunError::InvalidWorkingDir(e.to_string()))?;
    let resolved = if raw.is_empty() || raw == "${projectRoot}" {
        root
    } else {
        root.join(raw.replace("${projectRoot}", &root.to_string_lossy()))
    };
    if !resolved.is_dir() {
        return Err(RunError::InvalidWorkingDir(resolved.display().to_string()));
    }
    Ok(resolved)
}

/// Only the fixed script is interpreted by the shell. All target data travels as argv.
#[cfg(unix)]
pub fn login_shell_command(program: &str, args: &[String]) -> (String, Vec<String>) {
    let shell = std::env::var("SHELL")
        .ok()
        .filter(|s| {
            Path::new(s).is_absolute()
                && matches!(
                    Path::new(s).file_name().and_then(|v| v.to_str()),
                    Some("sh" | "zsh" | "bash" | "fish" | "dash" | "ksh")
                )
        })
        .unwrap_or_else(|| "/bin/sh".into());
    let script = if Path::new(&shell).ends_with("fish") {
        "exec $argv"
    } else {
        r#"exec "$0" "$@""#
    };
    let mut argv = vec!["-lc".into(), script.into(), program.into()];
    argv.extend_from_slice(args);
    (shell, argv)
}

/// Resolve PATHEXT wrappers and leave batch quoting to std::process::Command.
#[cfg(windows)]
pub fn login_shell_command(program: &str, args: &[String]) -> (String, Vec<String>) {
    if program.contains(['\\', '/']) {
        return (program.into(), args.to_vec());
    }
    let exe = std::env::var_os("PATH")
        .and_then(|path| flux_platform::process::find_in_path(program, &path))
        .and_then(|p| p.into_os_string().into_string().ok())
        .unwrap_or_else(|| program.into());
    (exe, args.to_vec())
}

/// ConPTY receives a raw program token, unlike std::process::Command.
pub fn terminal_command(program: &str, args: &[String]) -> (String, Vec<String>) {
    #[cfg(unix)]
    {
        login_shell_command(program, args)
    }
    #[cfg(windows)]
    {
        let (exe, _) = login_shell_command(program, &[]);
        format_windows_pty_command(&exe, args)
    }
}

#[cfg(any(windows, test))]
fn format_windows_pty_command(resolved_exe: &str, args: &[String]) -> (String, Vec<String>) {
    let exe = resolved_exe.trim_matches('"');
    let batch = exe
        .rsplit_once('.')
        .is_some_and(|(_, ext)| ext.eq_ignore_ascii_case("cmd") || ext.eq_ignore_ascii_case("bat"));
    if !batch {
        let program = if exe.contains([' ', '\t']) {
            format!("\"{exe}\"")
        } else {
            resolved_exe.to_owned()
        };
        return (program, args.to_vec());
    }
    let literal = |s: &str| format!("'{}'", s.replace('\'', "''"));
    let mut script = format!("& {}", literal(exe));
    if !args.is_empty() {
        let items = args.iter().map(|arg| literal(arg)).collect::<Vec<_>>();
        script.push_str(&format!(" @({})", items.join(", ")));
    }
    script.push_str("; if ($null -ne $LASTEXITCODE) { exit $LASTEXITCODE }");
    let bytes = script
        .encode_utf16()
        .flat_map(u16::to_le_bytes)
        .collect::<Vec<_>>();
    (
        "powershell.exe".into(),
        vec![
            "-NoProfile".into(),
            "-NonInteractive".into(),
            "-EncodedCommand".into(),
            base64(&bytes),
        ],
    )
}

#[cfg(any(windows, test))]
fn base64(bytes: &[u8]) -> String {
    const TABLE: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let mut block = [0; 4];
        block[1..=chunk.len()].copy_from_slice(chunk);
        let bits = u32::from_be_bytes(block);
        for i in 0..4 {
            let digit = (bits >> (18 - i * 6)) & 63;
            out.push(if i > chunk.len() {
                '='
            } else {
                TABLE[digit as usize] as char
            });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn quoted_empty_argument_is_preserved() {
        assert_eq!(
            split_command_line("tool '' 'a b'").unwrap(),
            ("tool".into(), vec!["".into(), "a b".into()])
        );
    }

    #[test]
    fn windows_pty_quotes_program_once() {
        let args = vec!["".into(), "a b".into(), " ".into()];
        let path = r"C:\Program Files\tool.exe";
        let quoted = format!("\"{path}\"");
        for program in [path, &quoted] {
            assert_eq!(
                format_windows_pty_command(program, &args),
                (quoted.clone(), args.clone())
            );
        }
    }

    fn decode(encoded: &str) -> String {
        let mut data = Vec::new();
        let (mut bits, mut count) = (0u32, 0);
        for ch in encoded.trim_end_matches('=').bytes() {
            let digit = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/"
                .iter()
                .position(|&b| b == ch)
                .unwrap();
            bits = bits << 6 | digit as u32;
            count += 6;
            if count >= 8 {
                count -= 8;
                data.push((bits >> count) as u8);
            }
        }
        let words = data
            .chunks(2)
            .map(|p| u16::from_le_bytes([p[0], p[1]]))
            .collect::<Vec<_>>();
        String::from_utf16(&words).unwrap()
    }

    #[test]
    fn windows_pty_encodes_batch_literals() {
        let args = vec!["".into(), "a b".into(), r#""&|<>^%$'"#.into()];
        let (exe, argv) = format_windows_pty_command(r"C:\Мой путь\npm.cmd", &args);
        assert_eq!(exe, "powershell.exe");
        assert_eq!(
            argv[..3],
            ["-NoProfile", "-NonInteractive", "-EncodedCommand"]
        );
        assert_eq!(
            decode(&argv[3]),
            r#"& 'C:\Мой путь\npm.cmd' @('', 'a b', '"&|<>^%$'''); if ($null -ne $LASTEXITCODE) { exit $LASTEXITCODE }"#
        );
        let (_, argv) = format_windows_pty_command("a.BAT", &[]);
        assert_eq!(
            decode(&argv[3]),
            "& 'a.BAT'; if ($null -ne $LASTEXITCODE) { exit $LASTEXITCODE }"
        );
    }
}
