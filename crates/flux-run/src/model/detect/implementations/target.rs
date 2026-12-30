use crate::RunLanguage::{self, *};
use crate::{ConfigSource, RunConfig, RunKind};

pub(super) fn target(
    lang: RunLanguage,
    label: &str,
    name: &str,
    kind: RunKind,
    command: &str,
) -> RunConfig {
    let tag = match lang {
        Rust => "cargo",
        JavaScript => "node",
        Python => "py",
        Go => "go",
        Cpp => "cmake",
        Make => "make",
        _ => "other",
    };
    RunConfig {
        id: format!("auto-{tag}-{}-{}", kind.as_str(), command.replace(' ', "-")),
        name: name.into(),
        kind,
        language: lang,
        command: command.into(),
        source: ConfigSource::Auto,
        source_label: label.into(),
        ..RunConfig::new_project("", "")
    }
}

pub(super) fn safe_name(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with('-')
        && name
            .chars()
            .all(|c| c.is_alphanumeric() || "_-.:".contains(c))
}
