use flux_run::{ConfigSource, RunConfig, RunError};

use crate::base::input::single_line;
use crate::run::model::toolbar::{
    ConfigFault, ConfigForm, EnvField, format_command_for_input, resolve_edited_command,
    resolve_edited_env_value,
};

/// What an empty working folder means.
pub(in crate::run::model::toolbar) const PROJECT_ROOT: &str = "${projectRoot}";

impl ConfigForm {
    pub(crate) fn of(config: &RunConfig) -> Self {
        let env = config.env.iter().enumerate();
        Self {
            name: single_line(&config.name),
            kind: config.kind,
            command: single_line(&format_command_for_input(&config.command, &config.args)),
            cwd: single_line(config.cwd.as_deref().unwrap_or(PROJECT_ROOT)),
            pre_launch: single_line(config.pre_launch.as_deref().unwrap_or_default()),
            env: env
                .map(|(index, (key, value))| EnvField {
                    key: single_line(key),
                    value: single_line(value),
                    origin: Some(index),
                })
                .collect(),
        }
    }

    /// Whether both say the same: spaces around a text and empty rows of variables don't count.
    pub(in crate::run::model::toolbar) fn is_same(&self, other: &Self) -> bool {
        let rows = |form: &Self| -> Vec<(String, String)> {
            let rows = form.env.iter().filter(|row| !row.is_blank());
            rows.map(|row| (row.key.trim().to_string(), row.value.clone()))
                .collect()
        };
        self.kind == other.kind
            && self.name.trim() == other.name.trim()
            && self.command.trim() == other.command.trim()
            && self.cwd.trim() == other.cwd.trim()
            && self.pre_launch.trim() == other.pre_launch.trim()
            && rows(self) == rows(other)
    }

    /// The configuration of the project the form makes of `original`. What wasn't touched stays as it
    /// was, with everything one line can't show.
    pub(crate) fn to_config(&self, original: &RunConfig) -> RunConfig {
        let shown = Self::of(original);
        let (command, args) = resolve_edited_command(
            &self.command,
            &shown.command,
            &original.command,
            &original.args,
        )
        .unwrap_or_else(|_| (self.command.trim().to_string(), Vec::new()));
        let text = |now: &str, shown: &str, original: &Option<String>| match now.trim() {
            now if now == shown.trim() => original.clone(),
            "" => None,
            now => Some(now.to_string()),
        };
        let env = self.env.iter().filter(|row| !row.key.trim().is_empty());
        RunConfig {
            id: String::new(),
            name: self.name.trim().to_string(),
            kind: self.kind,
            language: original.language,
            source: ConfigSource::Project,
            source_label: flux_run::RUN_CONFIG_REL_PATH.into(),
            command,
            args,
            cwd: text(&self.cwd, &shown.cwd, &original.cwd),
            pre_launch: text(&self.pre_launch, &shown.pre_launch, &original.pre_launch),
            env: env
                .map(|row| (row.key.trim().to_string(), row.value_of(original)))
                .collect(),
            // The window doesn't show it: it is written in the file by hand.
            debug: original.debug.clone(),
        }
    }

    /// What keeps the form from being saved, the first thing from the top.
    pub(crate) fn fault(&self, original: &RunConfig) -> Option<ConfigFault> {
        let config = self.to_config(original);
        if config.name.is_empty() {
            return Some(ConfigFault::NoName);
        }
        // With arguments of its own the command isn't split.
        let command = match config.args.is_empty() {
            true => flux_run::split_command_line(&config.command).map(drop),
            false => Ok(()),
        };
        match command {
            Err(RunError::EmptyCommand) => return Some(ConfigFault::NoCommand),
            Err(_) => return Some(ConfigFault::BadCommand),
            Ok(()) => {}
        }
        if let Some(before) = &config.pre_launch
            && !before.trim().is_empty()
            && flux_run::split_command_line(before).is_err()
        {
            return Some(ConfigFault::BadPreLaunch);
        }
        self.variables_fault()
    }

    fn variables_fault(&self) -> Option<ConfigFault> {
        let mut names: Vec<&str> = Vec::new();
        for (index, row) in self.env.iter().enumerate() {
            let name = row.key.trim();
            if row.is_blank() {
                continue;
            }
            if name.is_empty() || name.contains(['=', '\0']) {
                return Some(ConfigFault::BadVariable(index));
            }
            if names.iter().any(|other| is_same_variable(other, name)) {
                return Some(ConfigFault::SameVariable(index));
            }
            names.push(name);
        }
        None
    }
}

/// Windows doesn't tell the case of the names apart.
fn is_same_variable(a: &str, b: &str) -> bool {
    match cfg!(windows) {
        true => a.eq_ignore_ascii_case(b),
        false => a == b,
    }
}

impl EnvField {
    fn is_blank(&self) -> bool {
        self.key.trim().is_empty() && self.value.is_empty()
    }

    fn value_of(&self, original: &RunConfig) -> String {
        match self.origin.and_then(|index| original.env.get(index)) {
            Some((_, raw)) => resolve_edited_env_value(&self.value, &single_line(raw), raw),
            None => self.value.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn original() -> RunConfig {
        let mut config = RunConfig::new_project("proj-1", "Server");
        config.command = "tool".into();
        config.args = vec!["a\tb".into(), "".into()];
        config.env = vec![("TEXT".into(), "one\ntwo".into())];
        config.debug = Some(flux_run::RunDebug {
            adapter: Some("debugpy".into()),
            ..Default::default()
        });
        config
    }

    #[test]
    fn what_nobody_touched_is_saved_as_it_was() {
        let mut original = original();
        original.cwd = None;
        let mut form = ConfigForm::of(&original);
        form.name = "Client ".into();
        let saved = form.to_config(&original);
        assert_eq!(saved.name, "Client");
        assert_eq!(saved.args, original.args);
        assert_eq!(saved.env, original.env);
        assert_eq!(saved.debug, original.debug);
        assert_eq!(saved.cwd, None, "no folder was named, and none appears");
        form.env[0].value = "three".into();
        form.cwd = "web".into();
        let saved = form.to_config(&original);
        assert_eq!(saved.env, [("TEXT".to_string(), "three".to_string())]);
        assert_eq!(saved.cwd.as_deref(), Some("web"));
    }

    #[test]
    fn an_empty_row_is_no_change() {
        let shown = ConfigForm::of(&original());
        let mut form = shown.clone();
        form.env.push(EnvField::default());
        form.command.push(' ');
        assert!(form.is_same(&shown));
        form.env[1].key = "PORT".into();
        assert!(!form.is_same(&shown));
    }

    #[test]
    fn every_fault_is_found_before_the_launch() {
        let original = original();
        let fault = |change: fn(&mut ConfigForm)| {
            let mut form = ConfigForm::of(&original);
            change(&mut form);
            form.fault(&original)
        };
        assert_eq!(fault(|_| {}), None);
        assert_eq!(
            fault(|form| form.name = " ".into()),
            Some(ConfigFault::NoName)
        );
        assert_eq!(
            fault(|form| form.command.clear()),
            Some(ConfigFault::NoCommand)
        );
        assert_eq!(
            fault(|form| form.command = "cargo 'run".into()),
            Some(ConfigFault::BadCommand)
        );
        assert_eq!(
            fault(|form| form.pre_launch = "cargo \"build".into()),
            Some(ConfigFault::BadPreLaunch)
        );
        assert_eq!(fault(|form| form.pre_launch = "  ".into()), None);
        assert_eq!(
            fault(|form| form.env[0].key.clear()),
            Some(ConfigFault::BadVariable(0))
        );
        assert_eq!(
            fault(|form| form.env[0].key = "A=B".into()),
            Some(ConfigFault::BadVariable(0))
        );
        fn add(form: &mut ConfigForm, key: &str) {
            form.env.push(EnvField {
                key: key.into(),
                ..EnvField::default()
            })
        }
        // An empty row between the two doesn't move the place.
        assert_eq!(
            fault(|form| {
                add(form, "");
                add(form, " TEXT ");
            }),
            Some(ConfigFault::SameVariable(2))
        );
        assert_eq!(fault(|form| add(form, "OTHER")), None);
    }
}
