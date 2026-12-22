use std::cmp::Ordering;
use std::collections::HashMap;

use gpui::Global;

#[cfg(test)]
use crate::search::services::command_usage::parse;
use crate::search::services::command_usage::{CommandUsage, Usage, to_json, write};

/// How many commands the file remembers.
pub const MAX_COMMANDS: usize = 500;

impl Global for CommandUsage {}

impl CommandUsage {
    /// One more choice of the command `key` at `now`; the least used are forgotten past
    /// [`MAX_COMMANDS`].
    pub(in crate::search::services::command_usage) fn record(&mut self, key: &str, now: u64) {
        let usage = self.commands.get(key).copied().unwrap_or(Usage {
            count: 0,
            last_used: now,
            rank: 0.,
        });
        self.commands.insert(key.to_string(), usage.chosen(now));
        prune(&mut self.commands, now);
    }

    pub(in crate::search::services::command_usage) fn save(&self) {
        if let Some(path) = &self.path
            && let Err(error) = write(path, &to_json(&self.commands))
        {
            eprintln!("flux: can't save {}: {error}", path.display());
        }
    }
}

/// Past [`MAX_COMMANDS`], the commands of the least frecency are forgotten.
fn prune(commands: &mut HashMap<String, Usage>, now: u64) {
    if commands.len() <= MAX_COMMANDS {
        return;
    }
    let mut by_frecency: Vec<(String, f64)> = commands
        .iter()
        .map(|(key, usage)| (key.clone(), usage.frecency(now)))
        .collect();
    by_frecency.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(Ordering::Equal));
    for (key, _) in by_frecency.into_iter().skip(MAX_COMMANDS) {
        commands.remove(&key);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::search::services::command_usage::{load, store_path_for};
    use std::ffi::OsString;
    use std::fs;
    use std::path::PathBuf;

    const DAY: u64 = 86_400;

    const NOW: u64 = 1_760_000_000;

    /// Each test has its own temporary directory: tests run in parallel.
    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "flux-command-usage-test-{}-{name}",
            std::process::id()
        ));
        fs::remove_dir_all(&dir).ok();
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn rank_grows_with_choices_and_halves_every_week() {
        let mut store = CommandUsage::default();
        store.record("editor::Save", NOW);
        store.record("editor::Save", NOW);
        let usage = store.commands["editor::Save"];
        assert_eq!(usage.count, 2);
        assert_eq!(usage.last_used, NOW);
        assert!((usage.frecency(NOW) - 2.).abs() < 1e-9);
        assert!((usage.frecency(NOW + 7 * DAY) - 1.).abs() < 1e-9);
        assert!((usage.frecency(NOW + 14 * DAY) - 0.5).abs() < 1e-9);
        // A choice a week later adds to what is left.
        store.record("editor::Save", NOW + 7 * DAY);
        let usage = store.commands["editor::Save"];
        assert_eq!(usage.count, 3);
        assert!((usage.frecency(NOW + 7 * DAY) - 2.).abs() < 1e-9);
        // A clock that went back doesn't make the command older.
        store.record("editor::Save", NOW);
        assert_eq!(store.commands["editor::Save"].last_used, NOW + 7 * DAY);
    }

    #[test]
    fn frequent_beats_recent_until_it_fades() {
        let mut store = CommandUsage::default();
        for _ in 0..5 {
            store.record("frequent", NOW - DAY);
        }
        store.record("recent", NOW - 3600);
        for _ in 0..20 {
            store.record("faded", NOW - 60 * DAY);
        }
        let frecency = |key: &str| store.commands[key].frecency(NOW);
        assert!(frecency("frequent") > frecency("recent"));
        assert!(frecency("recent") > frecency("faded"));
    }

    #[test]
    fn memory_survives_the_file() {
        let dir = temp_dir("round-trip");
        let path = dir.join("nested/command-usage.json");
        let mut store = CommandUsage {
            commands: HashMap::new(),
            path: Some(path.clone()),
        };
        store.record("editor::Save", NOW);
        store.record("plugin:flux.todo/refresh", NOW - DAY);
        store.record("plugin:flux.todo/refresh", NOW);
        store.save();
        let loaded = load(&path);
        assert_eq!(loaded.len(), 2);
        assert_eq!(loaded["editor::Save"], store.commands["editor::Save"]);
        let todo = loaded["plugin:flux.todo/refresh"];
        assert_eq!((todo.count, todo.last_used), (2, NOW));
        let rank = store.commands["plugin:flux.todo/refresh"].rank;
        assert!((todo.rank - rank).abs() < 1e-3);
        // No temporary file is left next to it.
        let names: Vec<_> = fs::read_dir(path.parent().unwrap())
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect();
        assert_eq!(names, ["command-usage.json"]);
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn broken_or_missing_files_are_an_empty_memory() {
        assert!(parse("not json").is_empty());
        assert!(parse("{}").is_empty());
        assert!(parse(r#"{"commands": []}"#).is_empty());
        // Entries that aren't well-formed are skipped, the rest stay.
        let parsed = parse(
            r#"{"commands": {
                "good": {"count": 2, "last_used": 1760000000, "rank": 1.5},
                "negative": {"count": 1, "last_used": 1760000000, "rank": -1},
                "text": {"count": "2", "last_used": 1760000000, "rank": 1},
                "": {"count": 1, "last_used": 1760000000, "rank": 1}
            }}"#,
        );
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed["good"].count, 2);
        assert!(load(&temp_dir("missing").join("none.json")).is_empty());
    }

    #[test]
    fn the_least_used_are_forgotten_past_the_limit() {
        let mut store = CommandUsage::default();
        for n in 0..MAX_COMMANDS {
            store.record(&format!("old::{n}"), NOW - 30 * DAY);
        }
        store.record("new::Fresh", NOW);
        assert_eq!(store.commands.len(), MAX_COMMANDS);
        assert!(store.commands.contains_key("new::Fresh"));
    }

    #[test]
    fn scenarios_without_a_file_keep_it_in_memory() {
        let home = Some(OsString::from("/Users/me"));
        assert_eq!(
            store_path_for(None, false, home.clone()),
            Some(crate::base::settings::support_file(
                "/Users/me",
                "command-usage.json"
            ))
        );
        assert_eq!(store_path_for(None, true, home.clone()), None);
        assert_eq!(
            store_path_for(Some("/tmp/usage.json".into()), true, home.clone()),
            Some(PathBuf::from("/tmp/usage.json"))
        );
        assert_eq!(store_path_for(Some(OsString::new()), true, home), None);
        assert_eq!(store_path_for(None, false, None), None);
        // In memory, a choice is remembered and nothing is written.
        let mut store = CommandUsage::default();
        store.record("editor::Save", NOW);
        store.save();
        assert_eq!(store.commands["editor::Save"].count, 1);
    }
}
