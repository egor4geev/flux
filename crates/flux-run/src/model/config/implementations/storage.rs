use super::super::structs::{document::Document, entry::Entry};
use crate::{ConfigSource, RunConfig, RunError, RunFile, RunLanguage, split_command_line};
use std::{
    fs,
    io::{self, Write},
    path::Path,
};

pub const RUN_CONFIG_REL_PATH: &str = ".flux/run.toml";

fn infer(entry: &Entry) -> RunLanguage {
    let program = if entry.args.is_empty() {
        split_command_line(&entry.command)
            .map(|p| p.0)
            .unwrap_or_default()
    } else {
        entry.command.clone()
    };
    let name = program
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    match name.trim_end_matches(".exe").trim_end_matches(".cmd") {
        "cargo" | "rustc" => RunLanguage::Rust,
        "npm" | "pnpm" | "yarn" | "bun" | "node" => RunLanguage::JavaScript,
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
            language: e.language.unwrap_or_else(|| infer(&e)),
            name: e.name,
            kind: e.kind,
            command: e.command,
            args: e.args,
            cwd: e.cwd,
            pre_launch: e.pre_launch,
            env: e.env.into_iter().collect(),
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
    };
    // A one-element array lets the serializer qualify nested tables as run.env.
    toml::to_string(&std::collections::BTreeMap::from([("run", [entry])])).unwrap_or_default()
}

fn io_error(e: io::Error) -> RunError {
    RunError::Io(e.to_string())
}

pub fn load_project_file(root: &Path) -> Result<RunFile, RunError> {
    let path = root.join(RUN_CONFIG_REL_PATH);
    match fs::metadata(&path) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(RunFile::default()),
        Ok(meta) if !meta.is_file() => return Err(RunError::Io("Expected a regular file".into())),
        Err(e) => return Err(io_error(e)),
        _ => {}
    }
    parse_toml(&fs::read_to_string(path).map_err(io_error)?)
}

pub fn save_project_file(root: &Path, configs: &[RunConfig]) -> Result<(), RunError> {
    let project: Vec<_> = configs
        .iter()
        .filter(|c| c.source == ConfigSource::Project)
        .cloned()
        .collect();
    let text = serialize_toml(&project);
    if parse_toml(&text)?.configs.len() != project.len() {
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
