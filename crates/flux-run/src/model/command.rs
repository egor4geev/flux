//! Command splitting and working-directory resolution for run targets.

use std::path::{Path, PathBuf};

use crate::api::{RunConfig, RunError, RunSpec};

/// Splits a shell-quoted command line into `(program, args)`.
pub fn split_command_line(raw: &str) -> Result<(String, Vec<String>), RunError> {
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
    let Some(raw) = raw.map(str::trim).filter(|s| !s.is_empty()) else {
        return Ok(project_root.to_path_buf());
    };
    let expanded = raw.replace("${projectRoot}", &project_root.to_string_lossy());
    let path = PathBuf::from(expanded);
    let resolved = if path.is_relative() {
        project_root.join(path)
    } else {
        path
    };
    if !resolved.is_dir() {
        return Err(RunError::InvalidWorkingDir(resolved.display().to_string()));
    }
    Ok(resolved)
}
