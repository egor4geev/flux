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
    // Windows looks for a program by a relative path from the folder of Flux, not from `cwd`.
    let local = |program: String| match cfg!(windows) {
        true => windows_program_path(&program, &cwd),
        false => program,
    };
    let pre_launch = pre_launch.map(|(program, args)| (local(program), args));
    Ok(RunSpec {
        program: local(program),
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
pub fn terminal_command(
    program: &str,
    args: &[String],
    cwd: &Path,
) -> Result<(String, Vec<String>), RunError> {
    #[cfg(unix)]
    {
        let _ = cwd;
        Ok(login_shell_command(program, args))
    }
    #[cfg(windows)]
    {
        let (exe, _) = login_shell_command(program, &[]);
        format_windows_pty_command(&windows_program_path(&exe, cwd), args)
    }
}

fn windows_program_path(program: &str, cwd: &Path) -> String {
    let program = program.trim_matches('"');
    if program.contains(['/', '\\']) && Path::new(program).is_relative() {
        let path = cwd.join(program);
        return std::path::absolute(&path)
            .unwrap_or(path)
            .to_string_lossy()
            .into_owned();
    }
    program.to_owned()
}

#[cfg(any(windows, test))]
fn format_windows_pty_command(
    resolved_exe: &str,
    args: &[String],
) -> Result<(String, Vec<String>), RunError> {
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
        return Ok((program, args.to_vec()));
    }
    if args.iter().any(|arg| arg.contains(['\r', '\n', '\0'])) {
        return Err(RunError::InvalidCommandSyntax(
            "A batch file takes no arguments with line breaks or NUL".into(),
        ));
    }
    if exe.contains(['"', '\r', '\n', '\0']) {
        return Err(RunError::InvalidCommandSyntax(
            "Invalid batch file path".into(),
        ));
    }
    // Windows PowerShell drops empty native arguments. Supply cmd's exact command
    // line, including outer /s quotes, and keep all target data out of PS syntax.
    // The `%` of the arguments needs the extensions (/e:on), see `push_batch_argument`.
    let mut line = String::from(r#"/d /e:on /v:off /s /c ""#);
    line.push('"');
    line.push_str(&exe.replace('%', LONE_PERCENT));
    line.push('"');
    for arg in args {
        line.push(' ');
        push_batch_argument(&mut line, arg);
    }
    line.push('"');
    let data = base64(
        &line
            .encode_utf16()
            .flat_map(u16::to_le_bytes)
            .collect::<Vec<_>>(),
    );
    let script = format!(
        "$ErrorActionPreference='Stop'; $p=New-Object System.Diagnostics.ProcessStartInfo; \
         $p.FileName=[Environment]::SystemDirectory+'\\cmd.exe'; $p.UseShellExecute=$false; \
         $p.Arguments=[Text.Encoding]::Unicode.GetString([Convert]::FromBase64String('{data}')); \
         $child=[Diagnostics.Process]::Start($p); $child.WaitForExit(); exit $child.ExitCode"
    );
    let bytes = script
        .encode_utf16()
        .flat_map(u16::to_le_bytes)
        .collect::<Vec<_>>();
    Ok((
        "powershell.exe".into(),
        vec![
            "-NoProfile".into(),
            "-NonInteractive".into(),
            "-EncodedCommand".into(),
            base64(&bytes),
        ],
    ))
}

/// A `%` that begins no variable. `%cd:~,%` is a part of the current folder, an empty one: what
/// follows the first `%` is taken for it and no longer for a name from the argument.
#[cfg(any(windows, test))]
const LONE_PERCENT: &str = "%%cd:~,%";

/// Adds an argument to the line `cmd.exe` gives a batch file, the way the standard library does.
/// `cmd.exe` reads the line twice, for itself and where the file passes `%*` on: quotes keep
/// `& | < > ^ ( )` plain both times. What needs no quotes goes without them, for files that compare
/// `"%1"` with a word.
#[cfg(any(windows, test))]
fn push_batch_argument(line: &mut String, arg: &str) {
    let is_plain = |char: char| {
        char.is_ascii_alphanumeric()
            || r"#$*+-./:?@\_".contains(char)
            || (!char.is_ascii() && !char.is_control())
    };
    // A `\` at the end would take in the quote of `"%1"`.
    let quoted = arg.is_empty() || arg.ends_with('\\') || !arg.chars().all(is_plain);
    if quoted {
        line.push('"');
    }
    let mut slashes = 0;
    for char in arg.chars() {
        match char {
            '"' => {
                // The program at the end reads `\"` as a quote and `\\` before it as one `\`.
                line.push_str(&"\\".repeat(slashes));
                line.push_str("\"\"");
            }
            '%' => line.push_str(LONE_PERCENT),
            _ => line.push(char),
        }
        slashes = if char == '\\' { slashes + 1 } else { 0 };
    }
    if quoted {
        line.push_str(&"\\".repeat(slashes));
        line.push('"');
    }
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
                format_windows_pty_command(program, &args).unwrap(),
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
        let args = vec!["".into(), "a b".into(), "--flag=val".into(), "$'".into()];
        let (exe, argv) = format_windows_pty_command(r"C:\Мой путь\npm.cmd", &args).unwrap();
        assert_eq!(exe, "powershell.exe");
        assert_eq!(
            argv[..3],
            ["-NoProfile", "-NonInteractive", "-EncodedCommand"]
        );
        let script = decode(&argv[3]);
        let data = script
            .split_once("FromBase64String('")
            .unwrap()
            .1
            .split_once('\'')
            .unwrap()
            .0;
        assert_eq!(
            decode(data),
            r#"/d /e:on /v:off /s /c ""C:\Мой путь\npm.cmd" "" "a b" "--flag=val" "$'"""#
        );
    }

    #[test]
    fn windows_batch_arguments_are_escaped() {
        for (arg, escaped) in [
            ("release", "release"),
            ("--port", "--port"),
            ("http://localhost:3000/", "http://localhost:3000/"),
            (r"C:\путь\a", r"C:\путь\a"),
            ("", r#""""#),
            ("a b", r#""a b""#),
            (r"C:\out\", r#""C:\out\\""#),
            (r"a b\\", r#""a b\\\\""#),
            ("?a=1&b=2", r#""?a=1&b=2""#),
            ("a|b<c>d^e(f)!", r#""a|b<c>d^e(f)!""#),
            ("100%", r#""100%%cd:~,%""#),
            ("%PATH%", r#""%%cd:~,%PATH%%cd:~,%""#),
            (r#"say "hi" & go"#, r#""say ""hi"" & go""#),
            (r#"a\"b"#, r#""a\\""b""#),
        ] {
            let mut line = String::new();
            push_batch_argument(&mut line, arg);
            assert_eq!(line, escaped, "{arg}");
        }
    }

    #[test]
    fn windows_batch_takes_no_line_breaks() {
        for char in ["\r", "\n", "\0"] {
            let args = [format!("before{char}after")];
            for program in ["a.BAT", "b.CmD"] {
                assert!(matches!(
                    format_windows_pty_command(program, &args),
                    Err(RunError::InvalidCommandSyntax(_))
                ));
            }
            assert_eq!(
                format_windows_pty_command("tool.exe", &args).unwrap().1,
                args
            );
        }
    }

    #[test]
    fn windows_paths_use_project_directory_before_quoting() {
        let cwd = std::env::temp_dir().join("my project");
        for program in [".venv/Scripts/pytest.exe", r"target\debug\app.exe"] {
            let path = windows_program_path(program, &cwd);
            assert_eq!(Path::new(&path), cwd.join(program));
            assert_eq!(
                format_windows_pty_command(&path, &[]).unwrap().0,
                format!("\"{path}\"")
            );
        }
        assert_eq!(windows_program_path("cargo", &cwd), "cargo");
    }
}
