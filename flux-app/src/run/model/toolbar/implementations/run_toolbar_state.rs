use std::path::Path;
use std::time::Instant;

use flux_run::{ConfigSource, RunConfig, RunState};

use crate::run::model::toolbar::RunToolbarState;

impl RunToolbarState {
    /// Loads project and auto-detected configurations for `root`, preserving the current selection
    /// when it still exists, and clearing any inactive error status so reused `proj-N` ids never
    /// inherit an old target's failure.
    pub(crate) fn reload(&mut self, root: Option<&Path>) {
        self.configs = root.map(flux_run::load_all).unwrap_or_default();
        self.ensure_valid_selection();
        self.clear_inactive_error();
    }

    /// Replaces the configuration list (e.g. after saving or deleting in `.flux/run.toml`) and
    /// selects `selected_id` when present, clearing any inactive error status.
    pub(crate) fn apply_configs(&mut self, configs: Vec<RunConfig>, selected_id: Option<String>) {
        self.configs = configs;
        if let Some(id) = selected_id {
            self.selected_id = Some(id);
        }
        self.ensure_valid_selection();
        self.clear_inactive_error();
    }

    /// Selects a configuration by id if it exists; clears any error status belonging to another target.
    pub(crate) fn select(&mut self, id: &str) -> bool {
        if self.configs.iter().any(|cfg| cfg.id == id) {
            self.selected_id = Some(id.to_string());
            self.clear_foreign_error();
            true
        } else {
            false
        }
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
        if self.is_active()
            && let Some(running) = self.running_config.as_ref()
        {
            return Some(running);
        }
        self.active_config()
    }

    /// The target to relaunch on Restart: the currently running target if active, else the selected one.
    pub(crate) fn restart_target(&self) -> Option<RunConfig> {
        if self.is_active()
            && let Some(running) = self.running_config.as_ref()
        {
            return Some(running.clone());
        }
        self.active_config().cloned()
    }

    /// Whether a launch or pre-launch step is currently active.
    pub(crate) fn is_active(&self) -> bool {
        matches!(self.state, RunState::Building | RunState::Running)
    }

    /// Increments the run generation and cancels any pending launch, subscriptions, or timer task.
    pub(crate) fn next_generation(&mut self) -> u64 {
        self.generation = self.generation.wrapping_add(1);
        self.pending_main = None;
        self.terminal_subscription = None;
        self.terminal_release_subscription = None;
        self.timer_task = None;
        self.started_at = None;
        self.generation
    }

    /// Transitions out of `Building` or `Running` when the process ends with `code`.
    /// Compares the full `RunConfig` snapshot against the currently selected target so even a
    /// reused `proj-N` id after deleting the running config never inherits its error pill.
    pub(crate) fn finish_with_exit(&mut self, code: Option<i32>) {
        let finished = self.running_config.take();
        self.pending_main = None;
        self.timer_task = None;
        self.started_at = None;
        if code == Some(0) {
            self.state = RunState::Idle;
            self.status_config_id = None;
            return;
        }
        if let Some(finished) = finished
            && self.active_config() == Some(&finished)
        {
            self.state = RunState::Exited { code };
            self.status_config_id = Some(finished.id);
        } else {
            self.state = RunState::Idle;
            self.status_config_id = None;
            self.active_terminal = None;
        }
    }

    /// Records a pre-spawn / spawn failure for `config` and clears any stale terminal link.
    pub(crate) fn fail_for(&mut self, config: Option<RunConfig>, message: String) {
        self.next_generation();
        self.active_terminal = None;
        self.running_config = None;
        if let Some(config) = config
            && self.active_config() == Some(&config)
        {
            self.state = RunState::Failed { message };
            self.status_config_id = Some(config.id);
        } else {
            self.state = RunState::Idle;
            self.status_config_id = None;
        }
    }

    /// Clears all active process handles and resets the toolbar state to `Idle`.
    pub(crate) fn reset_to_idle(&mut self) {
        self.next_generation();
        self.active_terminal = None;
        self.running_config = None;
        self.status_config_id = None;
        self.state = RunState::Idle;
    }

    /// Elapsed wall-clock time formatted as `MM:SS` while running.
    pub(crate) fn elapsed_label(&self) -> String {
        let secs = self
            .started_at
            .map(|start| Instant::now().saturating_duration_since(start).as_secs())
            .unwrap_or(0);
        format_elapsed(secs)
    }

    fn clear_inactive_error(&mut self) {
        if !self.is_active()
            && matches!(
                self.state,
                RunState::Exited { .. } | RunState::Failed { .. }
            )
        {
            self.state = RunState::Idle;
            self.status_config_id = None;
            self.active_terminal = None;
        }
    }

    fn clear_foreign_error(&mut self) {
        if self.is_active() {
            return;
        }
        let selected_id = self.active_config().map(|c| c.id.as_str());
        if matches!(
            self.state,
            RunState::Exited { .. } | RunState::Failed { .. }
        ) && self.status_config_id.as_deref() != selected_id
        {
            self.state = RunState::Idle;
            self.status_config_id = None;
            self.active_terminal = None;
        }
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
    use super::*;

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

    #[test]
    fn displayed_config_keeps_running_target_even_when_selection_changes_or_list_empties() {
        let (a, b) = two_targets();
        let mut state = RunToolbarState::default();
        state.apply_configs(vec![a.clone(), b], Some("proj-1".into()));
        state.running_config = Some(a);
        state.state = RunState::Running;

        assert!(state.select("proj-2"));
        assert_eq!(
            state.displayed_config().map(|c| c.name.as_str()),
            Some("Target A")
        );
        assert_eq!(
            state.restart_target().map(|c| c.name),
            Some("Target A".into())
        );

        state.apply_configs(Vec::new(), None);
        assert_eq!(
            state.displayed_config().map(|c| c.name.as_str()),
            Some("Target A")
        );
    }

    #[test]
    fn error_from_a_is_cleared_when_b_is_selected_before_or_after_exit() {
        let (a, b) = two_targets();
        // Order 1: start A -> select B -> A exits with error (main or pre_launch) -> Idle.
        let mut state = RunToolbarState::default();
        state.apply_configs(vec![a.clone(), b.clone()], Some("proj-1".into()));
        state.running_config = Some(a.clone());
        state.state = RunState::Building;
        assert!(state.select("proj-2"));
        state.finish_with_exit(Some(101));
        assert_eq!(state.state, RunState::Idle);
        assert!(state.status_config_id.is_none());

        // Order 2: A exits with error -> error shown for A -> select B -> error cleared.
        state.select("proj-1");
        state.running_config = Some(a);
        state.state = RunState::Running;
        state.finish_with_exit(Some(2));
        assert_eq!(state.state, RunState::Exited { code: Some(2) });
        assert_eq!(state.status_config_id.as_deref(), Some("proj-1"));

        assert!(state.select("proj-2"));
        assert_eq!(state.state, RunState::Idle);
        assert!(state.status_config_id.is_none());
    }

    #[test]
    fn reloading_configs_clears_inactive_error_even_when_proj_id_is_reused() {
        let (a, b) = two_targets();
        let mut state = RunToolbarState::default();
        state.apply_configs(vec![a.clone(), b.clone()], Some("proj-1".into()));
        state.running_config = Some(a);
        state.state = RunState::Running;
        state.finish_with_exit(Some(1));
        assert_eq!(state.state, RunState::Exited { code: Some(1) });
        assert_eq!(state.status_config_id.as_deref(), Some("proj-1"));

        // Order 1: A fails -> delete A -> B becomes `proj-1` -> stale error is cleared.
        let mut b_reused = b.clone();
        b_reused.id = "proj-1".into();
        state.apply_configs(vec![b_reused.clone()], Some("proj-1".into()));
        assert_eq!(state.state, RunState::Idle);
        assert!(state.status_config_id.is_none());
        assert!(state.active_terminal.is_none());

        // Order 2: start A (`proj-1`) -> while A is running, delete A so B becomes `proj-1` ->
        // A exits with error -> full `RunConfig` comparison rejects reused id -> Idle.
        let (a2, mut b2) = two_targets();
        state.apply_configs(vec![a2.clone(), b2.clone()], Some("proj-1".into()));
        state.running_config = Some(a2);
        state.state = RunState::Running;
        b2.id = "proj-1".into();
        state.apply_configs(vec![b2], Some("proj-1".into()));
        state.finish_with_exit(Some(1));
        assert_eq!(state.state, RunState::Idle);
        assert!(state.status_config_id.is_none());
        assert!(state.active_terminal.is_none());
    }
}
