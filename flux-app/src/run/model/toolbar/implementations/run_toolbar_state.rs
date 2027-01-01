use std::path::PathBuf;
use std::time::Instant;

use flux_run::{ConfigSource, RunConfig};

use crate::run::model::tabs::RunTabs;
use crate::run::model::toolbar::RunToolbarState;

impl RunToolbarState {
    /// Replaces the configuration list (read from the project, or saved in its editor) and chooses
    /// `selected_id` when present.
    pub(crate) fn apply_configs(&mut self, configs: Vec<RunConfig>, selected_id: Option<String>) {
        self.configs = configs;
        if let Some(id) = selected_id {
            self.selected_id = Some(id);
        }
        self.ensure_valid_selection();
    }

    /// Selects a configuration by id if it exists.
    pub(crate) fn select(&mut self, id: &str) -> bool {
        let known = self.configs.iter().any(|cfg| cfg.id == id);
        if known {
            self.selected_id = Some(id.to_string());
        }
        known
    }

    /// `config` as the project has it now; nothing — it isn't there any more. Its id goes by the place
    /// in the file: under the id of one that is gone there may be another.
    pub(crate) fn as_it_is_now(&self, config: &RunConfig) -> Option<&RunConfig> {
        let mut own = self.configs.iter();
        let own = own.find(|it| it.id == config.id && it.name == config.name);
        let of_file = |it: &&RunConfig| it.source == ConfigSource::Project;
        let named = || {
            let mut named = self.configs.iter().filter(of_file);
            named.find(|it| it.name == config.name)
        };
        own.or_else(|| Some(config).filter(of_file).and_then(|_| named()))
    }

    /// The currently selected configuration, falling back to the first available one.
    pub(crate) fn active_config(&self) -> Option<&RunConfig> {
        if let Some(id) = self.selected_id.as_deref()
            && let Some(cfg) = self.configs.iter().find(|cfg| cfg.id == id)
        {
            return Some(cfg);
        }
        self.configs.first()
    }

    /// The target displayed in the title bar capsule: the live running target while active so the
    /// status pill and Stop button always belong to the actual running process, otherwise the
    /// selected configuration.
    pub(crate) fn displayed_config(&self) -> Option<&RunConfig> {
        self.running_config
            .as_ref()
            .or_else(|| self.active_config())
    }

    /// Takes the state of the runs: of the chosen configuration if it runs, else of the one
    /// started last, else how the chosen one failed. A run that was stopped or ended well leaves
    /// the capsule as it was before.
    pub(crate) fn follow(&mut self, runs: &RunTabs) {
        let own = self.active_config().and_then(|config| runs.of(config));
        let live = own
            .filter(|run| run.is_active())
            .or_else(|| runs.last_configuration());
        let shown = live.or(own.filter(|run| run.is_failed()));
        self.shown_run = shown.or(own).map(|run| run.id);
        self.running_config = live.map(|run| run.request.config.clone());
        self.started_at = live.and_then(|run| run.started_at);
        self.state = shown.map(|run| run.state.clone()).unwrap_or_default();
    }

    /// Elapsed wall-clock time formatted as `MM:SS` while running.
    pub(crate) fn elapsed_label(&self) -> String {
        let secs = self
            .started_at
            .map(|start| Instant::now().saturating_duration_since(start).as_secs())
            .unwrap_or(0);
        format_elapsed(secs)
    }

    fn ensure_valid_selection(&mut self) {
        let valid = self
            .selected_id
            .as_deref()
            .is_some_and(|id| self.configs.iter().any(|cfg| cfg.id == id));
        if !valid {
            self.selected_id = self.configs.first().map(|cfg| cfg.id.clone());
        }
    }
}

/// Whether the files changed on the disk (none — anything might have) can change what the project
/// offers to run.
pub(crate) fn changes_configs(paths: Option<&[PathBuf]>) -> bool {
    const SOURCES: [&str; 12] = [
        "Cargo.toml",
        "package.json",
        "pyproject.toml",
        "setup.py",
        "setup.cfg",
        "pytest.ini",
        "manage.py",
        "requirements.txt",
        "go.mod",
        "Makefile",
        "makefile",
        "run.toml",
    ];
    paths.is_none_or(|paths| {
        paths
            .iter()
            .filter_map(|path| path.file_name())
            .any(|name| SOURCES.iter().any(|source| name == *source))
    })
}

/// Formats seconds as `MM:SS`.
pub(crate) fn format_elapsed(secs: u64) -> String {
    format!("{:02}:{:02}", secs / 60, secs % 60)
}

/// Filters configurations by name, display command, or source label (case-insensitive).
pub(crate) fn filter_configs<'a>(configs: &'a [RunConfig], query: &str) -> Vec<&'a RunConfig> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return configs.iter().collect();
    }
    configs
        .iter()
        .filter(|cfg| {
            cfg.name.to_lowercase().contains(&q)
                || cfg.display_command().to_lowercase().contains(&q)
                || cfg.source_label.to_lowercase().contains(&q)
        })
        .collect()
}

/// Splits `configs` into `(project_configs, auto_configs)` preserving order.
pub(crate) fn split_by_source<'a>(
    configs: &[&'a RunConfig],
) -> (Vec<&'a RunConfig>, Vec<&'a RunConfig>) {
    let mut project = Vec::new();
    let mut auto = Vec::new();
    for cfg in configs {
        match cfg.source {
            ConfigSource::Project => project.push(*cfg),
            ConfigSource::Auto => auto.push(*cfg),
        }
    }
    (project, auto)
}

#[cfg(test)]
mod tests {
    use flux_run::RunState;

    use super::*;
    use crate::run::api::RunRequest;

    fn two_targets() -> (RunConfig, RunConfig) {
        let mut a = RunConfig::new_project("proj-1", "Target A");
        a.command = "cargo run --bin a".into();
        let mut b = RunConfig::new_project("proj-2", "Target B");
        b.command = "cargo run --bin b".into();
        (a, b)
    }

    #[test]
    fn formats_elapsed_minutes_and_seconds() {
        assert_eq!(format_elapsed(0), "00:00");
        assert_eq!(format_elapsed(14), "00:14");
        assert_eq!(format_elapsed(65), "01:05");
        assert_eq!(format_elapsed(3600), "60:00");
    }

    #[test]
    fn filters_by_name_command_and_source() {
        let (a, mut b) = two_targets();
        b.source = ConfigSource::Auto;
        b.source_label = "pyproject.toml".into();
        b.command = "pytest tests/".into();
        let all = vec![a, b];

        assert_eq!(filter_configs(&all, "").len(), 2);
        assert_eq!(filter_configs(&all, "cargo").len(), 1);
        assert_eq!(filter_configs(&all, "pyproject").len(), 1);
        assert_eq!(filter_configs(&all, "nonexistent").len(), 0);
    }

    fn is_active(state: &RunToolbarState) -> bool {
        matches!(state.state, RunState::Building | RunState::Running)
    }

    fn run(runs: &mut RunTabs, config: &RunConfig) -> u64 {
        runs.open(RunRequest::configuration(config.clone())).0
    }

    #[test]
    fn what_starts_again_is_what_the_file_says_now() {
        let (a, b) = two_targets();
        let mut state = RunToolbarState::default();
        let mut fixed = a.clone();
        fixed.command = "node server.js".into();
        state.apply_configs(vec![fixed.clone(), b.clone()], None);
        assert_eq!(state.as_it_is_now(&a), Some(&fixed));

        // Another was written above it: the ids have moved, the names haven't.
        let place = |config: &RunConfig, id: &str| RunConfig {
            id: id.into(),
            ..config.clone()
        };
        let mut new = place(&b, "proj-1");
        new.name = "New".into();
        state.apply_configs(vec![new.clone(), place(&fixed, "proj-2")], None);
        let found = state.as_it_is_now(&a).unwrap();
        assert_eq!(
            (found.id.as_str(), &found.command),
            ("proj-2", &fixed.command)
        );

        // It is gone, and what has its id now is something else.
        state.apply_configs(vec![new], None);
        assert_eq!(state.as_it_is_now(&a), None);
        let mark = RunConfig {
            source: ConfigSource::Auto,
            ..place(&a, "")
        };
        state.apply_configs(vec![a.clone()], None);
        assert_eq!(state.as_it_is_now(&mark), None);
    }

    #[test]
    fn the_capsule_keeps_the_running_target_whatever_is_chosen() {
        let (a, b) = two_targets();
        let mut state = RunToolbarState::default();
        let mut runs = RunTabs::default();
        state.apply_configs(vec![a.clone(), b.clone()], Some("proj-1".into()));
        let first = run(&mut runs, &a);
        state.follow(&runs);
        assert!(is_active(&state));

        assert!(state.select("proj-2"));
        state.follow(&runs);
        assert_eq!(state.displayed_config(), Some(&a));
        assert_eq!(state.shown_run, Some(first));
        // Its own run comes before the others'.
        let second = run(&mut runs, &b);
        state.follow(&runs);
        assert_eq!(state.shown_run, Some(second));
        assert_eq!(state.displayed_config(), Some(&b));

        state.apply_configs(Vec::new(), None);
        state.follow(&runs);
        assert!(is_active(&state));
        assert_eq!(state.displayed_config(), Some(&b));
    }

    #[test]
    fn a_failure_is_shown_for_its_own_configuration_only() {
        let (a, b) = two_targets();
        let mut state = RunToolbarState::default();
        let mut runs = RunTabs::default();
        state.apply_configs(vec![a.clone(), b.clone()], Some("proj-1".into()));
        let first = run(&mut runs, &a);
        runs.end(first, RunState::Exited { code: Some(101) });
        state.follow(&runs);
        assert_eq!(state.state, RunState::Exited { code: Some(101) });
        assert_eq!(state.shown_run, Some(first));
        assert!(state.running_config.is_none());

        assert!(state.select("proj-2"));
        state.follow(&runs);
        assert_eq!(state.state, RunState::Idle);
        assert!(state.select("proj-1"));
        state.follow(&runs);
        assert_eq!(state.state, RunState::Exited { code: Some(101) });
        // `proj-1` was deleted, and `proj-2` took its id.
        let reused = RunConfig {
            id: "proj-1".into(),
            ..b
        };
        state.apply_configs(vec![reused], Some("proj-1".into()));
        state.follow(&runs);
        assert_eq!(state.state, RunState::Idle);
    }

    #[test]
    fn a_stopped_run_leaves_no_failure() {
        let (a, _) = two_targets();
        let mut state = RunToolbarState::default();
        let mut runs = RunTabs::default();
        state.apply_configs(vec![a.clone()], None);
        let id = run(&mut runs, &a);
        runs.ask_to_stop(id, None);
        runs.end(id, RunState::Exited { code: None });
        state.follow(&runs);
        assert_eq!(state.state, RunState::Idle);
        // Its output is still a click away.
        assert_eq!(state.shown_run, Some(id));
    }

    #[test]
    fn a_manifest_changes_the_configurations() {
        let changed = |path: &str| changes_configs(Some(&[PathBuf::from(path)]));
        assert!(changed("/project/crates/core/Cargo.toml"));
        assert!(changed("/project/.flux/run.toml"));
        assert!(!changed("/project/src/main.rs"));
        assert!(changes_configs(None));
    }
}
