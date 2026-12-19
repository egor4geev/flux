use crate::agents::model::session::FlowSessionPolicy;
use crate::plugins::tools::FlowToolFilter;

impl FlowSessionPolicy {
    pub(in crate::agents::model::session) fn tool_filter(&self) -> FlowToolFilter {
        FlowToolFilter {
            allow_write_tools: false,
            pinned_origin: if self.tainted {
                self.origin_plugin_id
                    .clone()
                    .zip(self.origin_target.clone())
            } else {
                None
            },
            grants: self.grants.clone(),
            private: self.private,
        }
    }

    /// Computes CLI-level built-in tool restrictions (`--tools` and `--disallowedTools`) enforced
    /// on the spawned agent process so user settings (e.g. pre-allowed Bash/Read/WebFetch in
    /// `~/.claude/settings.json`) can never bypass read-only or foreign-text taint isolation.
    pub(crate) fn cli_tool_restrictions(&self) -> (Option<Vec<String>>, Vec<String>) {
        let mut disallowed: Vec<String> = [
            "WebFetch",
            "WebSearch",
            "ExitPlanMode",
            "AskUserQuestion",
            "TodoWrite",
            "Agent",
            "Task",
        ]
        .into_iter()
        .map(str::to_string)
        .collect();
        if !self.read_only && self.worktree_root.is_some() {
            // Isolated worktree code mode: allow local file tools inside the worktree; NEVER allow
            // `Bash` when the run is tainted by foreign text (prevents shell exfiltration & escapes
            // outside the worktree while still letting the agent edit code cleanly).
            let mut allowed = vec![
                "Read".into(),
                "Grep".into(),
                "Glob".into(),
                "LS".into(),
                "Edit".into(),
                "Write".into(),
                "MultiEdit".into(),
                "NotebookEdit".into(),
            ];
            if self.tainted {
                disallowed.push("Bash".into());
            } else {
                allowed.push("Bash".into());
            }
            return (Some(allowed), disallowed);
        }
        disallowed.extend(
            ["Bash", "Edit", "Write", "MultiEdit", "NotebookEdit"]
                .into_iter()
                .map(str::to_string),
        );
        if self.tainted {
            disallowed.extend(
                ["Read", "Grep", "Glob", "LS", "NotebookRead"]
                    .into_iter()
                    .map(str::to_string),
            );
            // Disable all built-in tools; only pinned read-only MCP plugin tools remain available.
            (Some(Vec::new()), disallowed)
        } else {
            (
                Some(vec!["Read".into(), "Grep".into(), "Glob".into()]),
                disallowed,
            )
        }
    }
}
