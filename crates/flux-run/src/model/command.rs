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
    let exe = std::env::var_os("PATH")
        .and_then(|path| flux_platform::process::find_in_path(program, &path))
        .and_then(|p| p.into_os_string().into_string().ok())
        .unwrap_or_else(|| program.into());
    (exe, args.to_vec())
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
}
