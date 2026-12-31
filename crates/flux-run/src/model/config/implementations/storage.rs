use super::super::structs::{document::Document, entry::Entry};
use super::editing::edit;
use crate::{ConfigSource, RunConfig, RunError, RunFile, RunLanguage, split_command_line};
use std::{
    collections::BTreeMap,
    fs,
    io::{self, Read, Write},
    path::Path,
};

pub const RUN_CONFIG_REL_PATH: &str = ".flux/run.toml";

/// The language of a command that doesn't say its own.
pub(super) fn infer(command: &str, args: &[String]) -> RunLanguage {
    let program = if args.is_empty() {
        split_command_line(command).map(|p| p.0).unwrap_or_default()
    } else {
        command.to_string()
    };
    let name = program
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    match name.trim_end_matches(".exe").trim_end_matches(".cmd") {
        "cargo" | "rustc" => RunLanguage::Rust,
        "npm" | "npx" | "pnpm" | "yarn" | "bun" | "bunx" | "node" => RunLanguage::JavaScript,
        "python" | "python3" | "pytest" | "uv" => RunLanguage::Python,
        "go" => RunLanguage::Go,
        "cmake" | "ctest" => RunLanguage::Cpp,
        "make" => RunLanguage::Make,
        "sh" | "bash" | "zsh" => RunLanguage::Shell,
        _ => RunLanguage::Generic,
    }
}

pub fn parse_toml(source: &str) -> Result<RunFile, RunError> {
    let doc: Document = toml::from_str(source)
        .map_err(|e: toml::de::Error| RunError::InvalidToml(e.message().into()))?;
    let mut file = RunFile::default();
    for (i, e) in doc.run.into_iter().enumerate() {
        let n = i + 1;
        if e.name.trim().is_empty() || e.command.trim().is_empty() {
            return Err(RunError::InvalidToml(format!(
                "run {n} requires a non-empty name and command"
            )));
        }
        file.configs.push(RunConfig {
            id: format!("proj-{n}"),
            language: e.language.unwrap_or_else(|| infer(&e.command, &e.args)),
            name: e.name,
            kind: e.kind,
            command: e.command,
            args: e.args,
            cwd: e.cwd,
            pre_launch: e.pre_launch,
            env: e.env.into_iter().collect(),
            debug: e.debug,
            source: ConfigSource::Project,
            source_label: RUN_CONFIG_REL_PATH.into(),
        });
    }
    Ok(file)
}

pub fn serialize_toml(configs: &[RunConfig]) -> String {
    configs
        .iter()
        .map(render_single_toml_preview)
        .collect::<Vec<_>>()
        .join("\n")
}

pub fn render_single_toml_preview(c: &RunConfig) -> String {
    let entry = Entry {
        name: c.name.clone(),
        kind: c.kind,
        language: Some(c.language),
        command: c.command.clone(),
        args: c.args.clone(),
        cwd: c.cwd.clone(),
        pre_launch: c.pre_launch.clone(),
        env: c.env.iter().cloned().collect(),
        debug: c.debug.clone(),
    };
    // A one-element array lets the serializer qualify nested tables as run.env.
    toml::to_string(&BTreeMap::from([("run", [entry])])).unwrap_or_default()
}

fn io_error(e: io::Error) -> RunError {
    RunError::Io(e.to_string())
}

pub const MAX_RUN_TOML_BYTES: u64 = 1024 * 1024;

#[cfg(unix)]
fn open_config(root: &Path) -> io::Result<fs::File> {
    use rustix::fs::{Mode, OFlags, open, openat};
    // Pin the directory and refuse links or a blocking FIFO swapped in after metadata.
    let flags = OFlags::RDONLY | OFlags::CLOEXEC | OFlags::NOFOLLOW | OFlags::NONBLOCK;
    let dir = open(root.join(".flux"), flags | OFlags::DIRECTORY, Mode::empty())?;
    Ok(openat(dir, "run.toml", flags, Mode::empty())?.into())
}

#[cfg(windows)]
fn open_config(root: &Path) -> io::Result<fs::File> {
    use std::os::windows::fs::OpenOptionsExt;
    const FILE_FLAG_OPEN_REPARSE_POINT: u32 = 0x00200000;
    fs::OpenOptions::new()
        .read(true)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
        .open(root.join(RUN_CONFIG_REL_PATH))
}

fn check_file(meta: &fs::Metadata) -> Result<(), RunError> {
    if !meta.is_file() || meta.is_symlink() {
        return Err(RunError::Io("Expected a regular file".into()));
    }
    check_size(meta.len())
}

fn check_size(size: u64) -> Result<(), RunError> {
    if size > MAX_RUN_TOML_BYTES {
        return Err(RunError::Io("File exceeds 1 MiB limit".into()));
    }
    Ok(())
}

/// Read one bounded snapshot for both discovery and editing.
pub fn read_project_raw(root: &Path) -> Result<Option<String>, RunError> {
    match fs::symlink_metadata(root.join(".flux")) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(io_error(e)),
        Ok(meta) if meta.is_symlink() || !meta.is_dir() => {
            return Err(RunError::Io("Expected a .flux directory".into()));
        }
        _ => {}
    }
    match fs::symlink_metadata(root.join(RUN_CONFIG_REL_PATH)) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(io_error(e)),
        Ok(meta) => check_file(&meta)?,
    }
    let file = open_config(root).map_err(io_error)?;
    check_file(&file.metadata().map_err(io_error)?)?;
    let mut raw = String::new();
    let count = file
        .take(MAX_RUN_TOML_BYTES + 1)
        .read_to_string(&mut raw)
        .map_err(io_error)?;
    check_size(count as u64)?;
    Ok(Some(raw))
}

pub fn load_project_file(root: &Path) -> Result<RunFile, RunError> {
    read_project_raw(root)?
        .as_deref()
        .map(parse_toml)
        .transpose()
        .map(Option::unwrap_or_default)
}

/// Writes the project's configurations among `configs`. What a person has added to the file by hand
/// stays: comments, other fields and tables, the order.
pub fn save_project_file(root: &Path, configs: &[RunConfig]) -> Result<(), RunError> {
    let project: Vec<_> = configs
        .iter()
        .filter(|c| c.source == ConfigSource::Project)
        .cloned()
        .collect();
    let text = match read_project_raw(root)? {
        Some(raw) => edit(&raw, &project)?,
        None => serialize_toml(&project),
    };
    check_size(text.len() as u64)?;
    let written = parse_toml(&text)?.configs;
    if written.len() != project.len()
        || !(written.iter().zip(&project)).all(|(written, asked)| is_same(written, asked))
    {
        return Err(RunError::InvalidToml("Cannot serialize run entries".into()));
    }
    let dir = root.join(".flux");
    fs::create_dir_all(&dir).map_err(io_error)?;
    if dir.is_symlink() {
        return Err(RunError::Io(
            "Refusing to write through a .flux symlink".into(),
        ));
    }
    let mut tmp = tempfile::NamedTempFile::new_in(&dir).map_err(io_error)?;
    tmp.write_all(text.as_bytes()).map_err(io_error)?;
    tmp.persist(root.join(RUN_CONFIG_REL_PATH))
        .map_err(|e| io_error(e.error))?;
    Ok(())
}

/// The same configuration, wherever it stands in the file.
fn is_same(written: &RunConfig, asked: &RunConfig) -> bool {
    let env = |config: &RunConfig| config.env.iter().cloned().collect::<BTreeMap<_, _>>();
    let text = |config: &RunConfig| {
        (
            config.name.clone(),
            config.command.clone(),
            config.args.clone(),
            config.cwd.clone(),
            config.pre_launch.clone(),
        )
    };
    text(written) == text(asked)
        && (written.kind, written.language) == (asked.kind, asked.language)
        && written.debug == asked.debug
        && env(written) == env(asked)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::load_all;
    const VALID: &str = "[[run]]\nname='Example'\ncommand='example'\n";

    fn project() -> tempfile::TempDir {
        let root = tempfile::tempdir().unwrap();
        fs::create_dir(root.path().join(".flux")).unwrap();
        fs::write(root.path().join(RUN_CONFIG_REL_PATH), VALID).unwrap();
        root
    }

    fn rejected(root: &Path) {
        assert!(matches!(read_project_raw(root), Err(RunError::Io(_))));
        assert!(load_all(root).is_empty());
    }

    #[test]
    fn regular_project_config() {
        let dir = project();
        assert_eq!(
            read_project_raw(dir.path()).unwrap().as_deref(),
            Some(VALID)
        );
        assert_eq!(load_all(dir.path())[0].name, "Example");
    }

    #[cfg(unix)]
    #[test]
    fn symlink_directory() {
        let dir = project();
        let other = tempfile::tempdir().unwrap();
        std::os::unix::fs::symlink(dir.path().join(".flux"), other.path().join(".flux")).unwrap();
        rejected(other.path());
    }

    #[cfg(unix)]
    #[test]
    fn symlink_file() {
        let dir = project();
        let path = dir.path().join(RUN_CONFIG_REL_PATH);
        let target = dir.path().join("original");
        fs::rename(&path, &target).unwrap();
        std::os::unix::fs::symlink(target, path).unwrap();
        rejected(dir.path());
    }

    #[test]
    fn oversized_config() {
        let dir = project();
        let path = dir.path().join(RUN_CONFIG_REL_PATH);
        fs::OpenOptions::new()
            .write(true)
            .open(path)
            .unwrap()
            .set_len(MAX_RUN_TOML_BYTES + 1)
            .unwrap();
        rejected(dir.path());
    }
}
