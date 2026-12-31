use super::super::enums::config_source::ConfigSource;
use super::super::enums::run_kind::RunKind;
use super::super::enums::run_language::RunLanguage;
use super::super::structs::run_config::RunConfig;

impl RunConfig {
    /// Creates a new project configuration skeleton for the UI editor modal.
    pub fn new_project(id: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            kind: RunKind::App,
            language: RunLanguage::Generic,
            source: ConfigSource::Project,
            source_label: ".flux/run.toml".into(),
            command: String::new(),
            args: Vec::new(),
            cwd: Some("${projectRoot}".into()),
            pre_launch: None,
            env: Vec::new(),
            debug: None,
        }
    }

    /// The whole command as it is typed in a terminal: arguments that would fall apart there are
    /// quoted.
    pub fn display_command(&self) -> String {
        if self.args.is_empty() {
            return self.command.clone();
        }
        let mut line = quote(&self.command);
        for arg in &self.args {
            line.push(' ');
            line.push_str(&quote(arg));
        }
        line
    }
}

fn quote(arg: &str) -> String {
    let is_plain = |char: char| char.is_alphanumeric() || "+-./:@_=,%".contains(char);
    if !arg.is_empty() && arg.chars().all(is_plain) {
        return arg.to_string();
    }
    if !arg.contains('\'') {
        return format!("'{arg}'");
    }
    let mut quoted = String::from("\"");
    for char in arg.chars() {
        if matches!(char, '"' | '\\' | '$' | '`') {
            quoted.push('\\');
        }
        quoted.push(char);
    }
    quoted.push('"');
    quoted
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shown_command_can_be_typed() {
        let mut config = RunConfig::new_project("proj-1", "Tests");
        config.command = "npx".into();
        config.args = ["vitest", "a.test.ts", "-t", "^ ?it's free$", "", "--x=1"]
            .map(String::from)
            .to_vec();
        let shown = config.display_command();
        assert_eq!(
            shown,
            r#"npx vitest a.test.ts -t "^ ?it's free\$" '' --x=1"#
        );
        let (command, args) = crate::split_command_line(&shown).unwrap();
        assert_eq!((command, args), (config.command, config.args));
    }
}
