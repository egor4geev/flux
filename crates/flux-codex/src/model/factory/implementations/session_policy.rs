use flux_agent::factory::SessionStartOptions;
use flux_agent::types::ModeRole;

use crate::model::factory::SessionPolicy;
use crate::protocol::mode_role_from_id;

// --- Session policy & live connection ---

/// Whether Codex's read-only sandbox keeps a command from changing anything, so that it may run
/// unasked. Not on Windows: Codex has no sandbox there until the user turns one on, and the one that
/// needs no administrator let a command delete a file of the project (CLI 0.178.0, Windows x64).
pub(in crate::model::factory) const SANDBOX_HOLDS: bool = cfg!(not(windows));

impl SessionPolicy {
    pub(in crate::model::factory) fn from_options(options: &SessionStartOptions) -> Self {
        let strip = options.strip_user_extra_args;
        let read_only_forced = strip
            && options
                .builtin_tools
                .as_deref()
                .is_some_and(|tools| tools.is_empty());

        let raw_sandbox = match options.settings.custom_str("sandbox", "workspace-write") {
            "read-only" => "read-only",
            "danger-full-access" if !strip => "danger-full-access",
            _ => "workspace-write",
        };
        let configured_sandbox = if read_only_forced {
            "read-only".to_string()
        } else {
            raw_sandbox.to_string()
        };

        let raw_approval = match options.settings.custom_str("approval_policy", "on-request") {
            "untrusted" => "untrusted",
            "never" if !strip => "never",
            _ => "on-request",
        };
        let configured_approval = if read_only_forced {
            "untrusted".to_string()
        } else {
            raw_approval.to_string()
        };

        let image_generation =
            !read_only_forced && options.settings.custom_bool("image_generation", true);

        Self {
            configured_sandbox,
            configured_approval,
            image_generation,
            additional_dirs: options.additional_dirs.clone(),
            strip_user_extra_args: strip,
            read_only_forced,
            approvals_refused: options.approvals_refused,
        }
    }

    pub(in crate::model::factory) fn effective_sandbox_and_approval(
        &self,
        mode_id: &str,
    ) -> (&str, &str) {
        if self.read_only_forced {
            return ("read-only", "untrusted");
        }
        // A child that may only read, in whatever mode: with `untrusted` Codex asks about every
        // command, `cat` too, and Flux refuses all it asks for. So it reads in the sandbox and asks
        // only for a way out of it.
        if self.approvals_refused && SANDBOX_HOLDS {
            return ("read-only", "on-request");
        }
        match mode_role_from_id(mode_id) {
            ModeRole::Plan => ("read-only", "untrusted"),
            ModeRole::BypassPermissions if !self.strip_user_extra_args => {
                ("danger-full-access", "never")
            }
            // "Ask before edits" in a chat is Codex's own Read Only preset: it reads and runs the
            // commands that only read; an edit, or a command that writes, waits for the user's
            // answer (in `workspace-write` Codex edits the project unasked). Automations keep the
            // configured sandbox: their Default runs are answered by Flux's checks, and an approved
            // escalation would run outside the sandbox.
            ModeRole::Default if !self.strip_user_extra_args => {
                let approval = match self.configured_approval.as_str() {
                    "never" => "on-request",
                    other => other,
                };
                ("read-only", approval)
            }
            ModeRole::AcceptEdits => (&self.configured_sandbox, &self.configured_approval),
            _ => (&self.configured_sandbox, &self.configured_approval),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use flux_agent::config::AgentSettings;
    use serde_json::json;

    #[test]
    fn flow_session_policy_strips_dangerous_user_settings() {
        let mut settings = AgentSettings::default();
        settings
            .custom
            .insert("sandbox".into(), json!("danger-full-access"));
        settings
            .custom
            .insert("approval_policy".into(), json!("never"));
        settings
            .custom
            .insert("image_generation".into(), json!(true));

        let flow_opts = SessionStartOptions {
            settings: settings.clone(),
            strip_user_extra_args: true,
            builtin_tools: Some(Vec::new()),
            ..SessionStartOptions::default()
        };
        let policy = SessionPolicy::from_options(&flow_opts);
        assert_eq!(policy.configured_sandbox, "read-only");
        assert_eq!(policy.configured_approval, "untrusted");
        assert!(!policy.image_generation);
        assert_eq!(
            policy.effective_sandbox_and_approval("bypass-permissions"),
            ("read-only", "untrusted")
        );

        let interactive_opts = SessionStartOptions {
            settings,
            strip_user_extra_args: false,
            ..SessionStartOptions::default()
        };
        let interactive = SessionPolicy::from_options(&interactive_opts);
        assert_eq!(interactive.configured_sandbox, "danger-full-access");
        assert_eq!(interactive.configured_approval, "never");
        assert!(interactive.image_generation);
        assert_eq!(
            interactive.effective_sandbox_and_approval("plan"),
            ("read-only", "untrusted")
        );
        // "Ask before edits" asks even when the settings would let Codex go on unasked.
        assert_eq!(
            interactive.effective_sandbox_and_approval("default"),
            ("read-only", "on-request")
        );
        assert_eq!(
            interactive.effective_sandbox_and_approval("accept-edits"),
            ("danger-full-access", "never")
        );
    }

    #[test]
    fn bypass_is_full_access_only_for_the_selected_chat_mode() {
        let chat = SessionPolicy::from_options(&SessionStartOptions::default());
        let bypass = chat.effective_sandbox_and_approval("bypass-permissions");
        assert_eq!(bypass, ("danger-full-access", "never"));
        assert_eq!(
            crate::protocol::sandbox_policy_json(bypass.0, &["/project".into()]),
            json!({"type": "dangerFullAccess"})
        );
        assert_eq!(
            chat.effective_sandbox_and_approval("accept-edits"),
            ("workspace-write", "on-request")
        );
        assert_eq!(
            chat.effective_sandbox_and_approval("default"),
            ("read-only", "on-request")
        );
        assert_eq!(
            chat.effective_sandbox_and_approval("plan"),
            ("read-only", "untrusted")
        );

        let flow = SessionPolicy::from_options(&SessionStartOptions {
            strip_user_extra_args: true,
            builtin_tools: Some(vec!["Edit".into()]),
            ..SessionStartOptions::default()
        });
        assert_eq!(
            flow.effective_sandbox_and_approval("bypass-permissions"),
            ("workspace-write", "on-request")
        );
    }

    #[test]
    fn a_child_that_may_only_read_does_it_unasked_where_the_sandbox_holds() {
        let mut settings = AgentSettings::default();
        let custom = [
            ("sandbox", "danger-full-access"),
            ("approval_policy", "never"),
        ];
        settings
            .custom
            .extend(custom.map(|(key, value)| (key.into(), json!(value))));
        let child = SessionPolicy::from_options(&SessionStartOptions {
            settings,
            strip_user_extra_args: true,
            approvals_refused: true,
            builtin_tools: Some(vec!["Read".into()]),
            ..SessionStartOptions::default()
        });
        if cfg!(windows) {
            let plan = child.effective_sandbox_and_approval("plan");
            assert_eq!(plan, ("read-only", "untrusted"));
            return;
        }
        for mode in ["plan", "default", "accept-edits", "bypass-permissions"] {
            let policy = child.effective_sandbox_and_approval(mode);
            assert_eq!(policy, ("read-only", "on-request"), "{mode}");
        }
    }

    #[test]
    fn ask_mode_reads_freely_and_asks_before_edits_but_automations_keep_their_sandbox() {
        let chat = SessionPolicy::from_options(&SessionStartOptions::default());
        assert_eq!(
            chat.effective_sandbox_and_approval("default"),
            ("read-only", "on-request")
        );
        assert_eq!(
            chat.effective_sandbox_and_approval("accept-edits"),
            ("workspace-write", "on-request")
        );

        // A Worktree + Code step: Default, answered by the automation's checks.
        let flow = SessionPolicy::from_options(&SessionStartOptions {
            strip_user_extra_args: true,
            builtin_tools: Some(vec!["Edit".into()]),
            ..SessionStartOptions::default()
        });
        assert_eq!(
            flow.effective_sandbox_and_approval("default"),
            ("workspace-write", "on-request")
        );
    }
}
