use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use flux_agent::{ModeOption, ModeRole, find_mode_by_role};

use crate::api::OpenSessions;
use crate::model::history::SavedSubagent;

fn mode_rank(role: ModeRole) -> u8 {
    match role {
        ModeRole::Plan => 0,
        ModeRole::DontAsk => 1,
        ModeRole::Default => 2,
        ModeRole::AcceptEdits => 3,
        ModeRole::Auto => 4,
        ModeRole::BypassPermissions => 5,
        ModeRole::Custom => 6,
    }
}

impl SavedSubagent {
    /// Resolve only generated names under the active profile, never arbitrary saved paths.
    pub(crate) fn isolated_root(&self, settings: Option<&Path>) -> Option<PathBuf> {
        let name = self.worktree.as_deref()?;
        let (pid, timestamp) = name.strip_prefix("flux-agent-")?.split_once('-')?;
        pid.parse::<u32>().ok()?;
        timestamp.parse::<u128>().ok()?;
        Some(settings?.parent()?.join("subagent-worktrees").join(name))
    }

    /// Computes a safe mode override from persisted subagent constraints without ever escalating
    /// privileges above the session's configured mode or granting auto-approval modes from JSON.
    ///
    /// Returns `Err(fallback_plan_mode)` when `read_only` is set but `self.mode` is not a valid
    /// `ModeRole::Plan` mode for this agent, signalling the caller to lock the session closed.
    pub(crate) fn restored_mode(
        &self,
        available: &[ModeOption],
        current_role: ModeRole,
    ) -> Result<Option<String>, Option<String>> {
        if self.read_only {
            if available
                .iter()
                .any(|option| option.id == self.mode && option.role == ModeRole::Plan)
            {
                return Ok(Some(self.mode.clone()));
            }
            return Err(find_mode_by_role(available, ModeRole::Plan).map(|m| m.id.clone()));
        }
        let Some(role) = available
            .iter()
            .find(|option| option.id == self.mode)
            .map(|option| option.role)
        else {
            return Ok(None);
        };
        let restrictive = matches!(role, ModeRole::Plan | ModeRole::DontAsk | ModeRole::Default);
        if restrictive && mode_rank(role) <= mode_rank(current_role) {
            Ok(Some(self.mode.clone()))
        } else {
            Ok(None)
        }
    }

    /// Returns only the directories that must be scanned to restore `agent`'s pending open tabs.
    /// Closed or deleted isolated worktrees are skipped so they never trigger extra CLI spawns or
    /// reopen in the main project root.
    pub(crate) fn restore_roots(
        agent: &str,
        root: &Path,
        open: Option<&OpenSessions>,
        subagents: &BTreeMap<String, SavedSubagent>,
        settings: Option<&Path>,
    ) -> Vec<PathBuf> {
        let Some(open) = open else {
            return vec![root.to_owned()];
        };
        let mut roots = Vec::new();
        for (id, _) in &open.sessions {
            let entry_agent = open.agents.get(id).map_or("claude", String::as_str);
            if entry_agent != agent {
                continue;
            }
            let target = match subagents.get(id) {
                Some(saved) if saved.closed => None,
                Some(saved) if saved.worktree.is_some() => {
                    saved.isolated_root(settings).filter(|path| path.is_dir())
                }
                _ => Some(root.to_owned()),
            };
            if let Some(path) = target
                && !roots.contains(&path)
            {
                roots.push(path);
            }
        }
        roots
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::history::SessionPlace;

    fn sample_modes() -> Vec<ModeOption> {
        vec![
            ModeOption {
                id: "default".into(),
                name: "Default".into(),
                description: String::new(),
                role: ModeRole::Default,
            },
            ModeOption {
                id: "plan".into(),
                name: "Plan".into(),
                description: String::new(),
                role: ModeRole::Plan,
            },
            ModeOption {
                id: "dontAsk".into(),
                name: "DontAsk".into(),
                description: String::new(),
                role: ModeRole::DontAsk,
            },
            ModeOption {
                id: "acceptEdits".into(),
                name: "Accept".into(),
                description: String::new(),
                role: ModeRole::AcceptEdits,
            },
            ModeOption {
                id: "bypassPermissions".into(),
                name: "Bypass".into(),
                description: String::new(),
                role: ModeRole::BypassPermissions,
            },
        ]
    }

    #[test]
    fn only_a_generated_tree_name_resolves_under_this_profile() {
        let mut saved = SavedSubagent {
            mode: "default".into(),
            read_only: false,
            worktree: Some("flux-agent-123-456".into()),
            closed: false,
        };
        let settings = Some(Path::new("profile/settings.json"));
        assert_eq!(
            saved.isolated_root(settings),
            Some(PathBuf::from(
                "profile/subagent-worktrees/flux-agent-123-456"
            ))
        );
        assert!(saved.isolated_root(None).is_none());
        for path in [
            "../other",
            "flux-agent-123-456/../other",
            "/tmp",
            "flux-agent-1-2/foo",
        ] {
            saved.worktree = Some(path.into());
            assert!(saved.isolated_root(settings).is_none());
        }
    }

    #[test]
    fn restored_mode_enforces_read_only_and_never_escalates_from_json() {
        let modes = sample_modes();
        let ro = SavedSubagent {
            mode: "plan".into(),
            read_only: true,
            worktree: None,
            closed: false,
        };
        assert_eq!(
            ro.restored_mode(&modes, ModeRole::BypassPermissions),
            Ok(Some("plan".into()))
        );

        // Tampered mode on a read-only subagent must fail closed with Plan fallback.
        let tampered_ro = SavedSubagent {
            mode: "bypassPermissions".into(),
            read_only: true,
            worktree: None,
            closed: false,
        };
        assert_eq!(
            tampered_ro.restored_mode(&modes, ModeRole::Default),
            Err(Some("plan".into()))
        );

        // Auto-approval or unknown modes in JSON must never elevate a default session.
        for mode in ["bypassPermissions", "acceptEdits", "yolo", "unknown"] {
            let edit = SavedSubagent {
                mode: mode.into(),
                read_only: false,
                worktree: None,
                closed: false,
            };
            assert_eq!(edit.restored_mode(&modes, ModeRole::Default), Ok(None));
        }

        // Restrictive saved modes stay applied when settings are more permissive, and never
        // escalate when settings are stricter.
        let default_sub = SavedSubagent {
            mode: "default".into(),
            read_only: false,
            worktree: None,
            closed: false,
        };
        assert_eq!(
            default_sub.restored_mode(&modes, ModeRole::BypassPermissions),
            Ok(Some("default".into()))
        );
        assert_eq!(default_sub.restored_mode(&modes, ModeRole::Plan), Ok(None));
        let dont_ask = SavedSubagent {
            mode: "dontAsk".into(),
            read_only: false,
            worktree: None,
            closed: false,
        };
        assert_eq!(
            dont_ask.restored_mode(&modes, ModeRole::Default),
            Ok(Some("dontAsk".into()))
        );
    }

    fn sample_subagents() -> BTreeMap<String, SavedSubagent> {
        BTreeMap::from([
            (
                "wt-live".into(),
                SavedSubagent {
                    mode: "default".into(),
                    read_only: false,
                    worktree: Some("flux-agent-1-2".into()),
                    closed: false,
                },
            ),
            (
                "wt-deleted".into(),
                SavedSubagent {
                    mode: "default".into(),
                    read_only: false,
                    worktree: Some("flux-agent-1-999".into()),
                    closed: false,
                },
            ),
            (
                "wt-closed".into(),
                SavedSubagent {
                    mode: "default".into(),
                    read_only: false,
                    worktree: Some("flux-agent-1-2".into()),
                    closed: true,
                },
            ),
        ])
    }

    #[test]
    fn restore_roots_scans_only_live_isolated_and_main_directories() {
        let tmp = std::env::temp_dir().join(format!("flux-restore-live-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        let settings = tmp.join("settings.json");
        let existing_wt = tmp.join("subagent-worktrees/flux-agent-1-2");
        let project = tmp.join("demo");
        std::fs::create_dir_all(&existing_wt).unwrap();
        std::fs::create_dir_all(&project).unwrap();
        let subagents = sample_subagents();

        let open_isolated = OpenSessions {
            sessions: vec![("wt-live".into(), SessionPlace::Editor)],
            active: None,
            agents: BTreeMap::from([("wt-live".into(), "chatgpt".into())]),
        };
        assert_eq!(
            SavedSubagent::restore_roots(
                "chatgpt",
                &project,
                Some(&open_isolated),
                &subagents,
                Some(&settings),
            ),
            vec![existing_wt.clone()]
        );

        let open_both = OpenSessions {
            sessions: vec![
                ("parent".into(), SessionPlace::Editor),
                ("wt-live".into(), SessionPlace::Editor),
            ],
            active: None,
            agents: BTreeMap::from([
                ("parent".into(), "gemini".into()),
                ("wt-live".into(), "gemini".into()),
            ]),
        };
        assert_eq!(
            SavedSubagent::restore_roots(
                "gemini",
                &project,
                Some(&open_both),
                &subagents,
                Some(&settings),
            ),
            vec![project, existing_wt]
        );
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn restore_roots_skips_closed_or_deleted_worktrees() {
        let tmp = std::env::temp_dir().join(format!("flux-restore-closed-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        let settings = tmp.join("settings.json");
        let existing_wt = tmp.join("subagent-worktrees/flux-agent-1-2");
        let project = tmp.join("demo");
        std::fs::create_dir_all(&existing_wt).unwrap();
        std::fs::create_dir_all(&project).unwrap();
        let subagents = sample_subagents();

        let open_deleted = OpenSessions {
            sessions: vec![
                ("wt-deleted".into(), SessionPlace::Editor),
                ("wt-closed".into(), SessionPlace::Editor),
            ],
            active: None,
            agents: BTreeMap::from([
                ("wt-deleted".into(), "chatgpt".into()),
                ("wt-closed".into(), "chatgpt".into()),
            ]),
        };
        assert!(
            SavedSubagent::restore_roots(
                "chatgpt",
                &project,
                Some(&open_deleted),
                &subagents,
                Some(&settings),
            )
            .is_empty()
        );
        let _ = std::fs::remove_dir_all(&tmp);
    }
}
