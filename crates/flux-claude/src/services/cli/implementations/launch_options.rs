use crate::services::cli::LaunchOptions;

/// The flag that lets a session switch to bypass permissions later (`set_permission_mode`).
const ALLOW_SKIPPING_PERMISSIONS: &str = "--allow-dangerously-skip-permissions";

impl LaunchOptions {
    /// The arguments of `claude` in host mode.
    pub fn args(&self) -> Vec<String> {
        let mut args: Vec<String> = [
            "-p",
            "--input-format",
            "stream-json",
            "--output-format",
            "stream-json",
            "--verbose",
            "--include-partial-messages",
            "--permission-prompt-tool",
            "stdio",
            // Readable (summarized) thinking instead of empty blocks.
            "--thinking-display",
            "summarized",
            // A subagent's text and thinking, not only its tool calls.
            "--forward-subagent-text",
        ]
        .into_iter()
        .map(str::to_string)
        .collect();
        if let Some(model) = &self.model {
            args.extend(["--model".into(), model.clone()]);
        }
        if let Some(mode) = self.permission_mode {
            args.extend(["--permission-mode".into(), mode.wire().into()]);
        }
        if let Some(effort) = self.effort {
            args.extend(["--effort".into(), effort.wire().into()]);
        }
        if let Some(resume) = &self.resume {
            args.extend(["--resume".into(), resume.clone()]);
            if let Some(at) = &self.resume_at {
                args.extend(["--resume-session-at".into(), at.clone()]);
            }
        }
        // A new session's own id; a resumed one is named by `--resume` (the CLI refuses both).
        if let Some(id) = self.session_id.as_ref().filter(|_| self.resume.is_none()) {
            args.extend(["--session-id".into(), id.clone()]);
        }
        // Bypass permissions can be chosen in the chat at any time: the CLI switches to it only
        // when started allowing it. The flag only allows it — the session starts in its own mode.
        // Automated flow runs disable this so bypassPermissions can never be activated.
        let allowed = self.extra_args.iter().any(|arg| {
            arg == ALLOW_SKIPPING_PERMISSIONS || arg == "--dangerously-skip-permissions"
        });
        if !self.disallow_skip_permissions && !allowed {
            args.push(ALLOW_SKIPPING_PERMISSIONS.into());
        }
        if let Some(tools) = &self.builtin_tools {
            args.push(format!("--tools={}", tools.join(",")));
        }
        if !self.disallowed_tools.is_empty() {
            args.push(format!(
                "--disallowedTools={}",
                self.disallowed_tools.join(",")
            ));
        }
        if let Some(file) = &self.append_system_prompt_file {
            args.push("--append-system-prompt-file".into());
            args.push(file.display().to_string());
        }
        if self.no_session_persistence {
            args.push("--no-session-persistence".into());
        }
        args.extend(self.extra_args.iter().cloned());
        args
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    use crate::types::{Effort, PermissionMode};

    #[test]
    fn host_mode_arguments() {
        let options = LaunchOptions {
            cwd: PathBuf::from("/tmp/p"),
            model: Some("opus".into()),
            permission_mode: Some(PermissionMode::AcceptEdits),
            effort: Some(Effort::High),
            resume: Some("abc".into()),
            ..LaunchOptions::default()
        };
        let args = options.args();
        assert_eq!(
            &args[..5],
            [
                "-p",
                "--input-format",
                "stream-json",
                "--output-format",
                "stream-json"
            ]
        );
        let joined = args.join(" ");
        assert!(joined.contains("--permission-prompt-tool stdio"));
        assert!(joined.contains("--model opus"));
        assert!(joined.contains("--permission-mode acceptEdits"));
        assert!(joined.contains("--effort high"));
        assert!(joined.contains("--resume abc"));
        assert!(!joined.contains("--resume-session-at"));
        let at = LaunchOptions {
            resume_at: Some("e1".into()),
            ..options.clone()
        };
        assert!(
            at.args()
                .join(" ")
                .contains("--resume abc --resume-session-at e1")
        );
        // Without a session to resume there is nothing to cut.
        let fresh = LaunchOptions { resume: None, ..at };
        assert!(!fresh.args().join(" ").contains("--resume-session-at"));
    }

    #[test]
    fn bypass_permissions_can_always_be_chosen() {
        let count = |options: &LaunchOptions| {
            let args = options.args();
            let allow = args.iter().filter(|arg| *arg == ALLOW_SKIPPING_PERMISSIONS);
            (
                allow.count(),
                args.contains(&"--dangerously-skip-permissions".to_string()),
            )
        };
        assert_eq!(count(&LaunchOptions::default()), (1, false));
        // The settings' extra arguments have it already: not twice.
        let given = LaunchOptions {
            extra_args: vec![ALLOW_SKIPPING_PERMISSIONS.into()],
            ..LaunchOptions::default()
        };
        assert_eq!(count(&given), (1, false));
        let skipping = LaunchOptions {
            extra_args: vec!["--dangerously-skip-permissions".into()],
            ..LaunchOptions::default()
        };
        assert_eq!(count(&skipping), (0, true));
    }

    #[test]
    fn flow_hardened_launch_strips_skip_permissions_and_applies_tool_restrictions() {
        let tainted = LaunchOptions {
            permission_mode: Some(PermissionMode::Default),
            disallow_skip_permissions: true,
            builtin_tools: Some(Vec::new()),
            disallowed_tools: vec!["Bash".into(), "Edit".into(), "Read".into()],
            ..LaunchOptions::default()
        };
        let args = tainted.args();
        assert!(
            args.windows(2)
                .any(|w| w == ["--permission-mode", "default"])
        );
        assert!(!args.iter().any(|a| a == ALLOW_SKIPPING_PERMISSIONS));
        assert!(!args.iter().any(|a| a == "--dangerously-skip-permissions"));
        assert!(args.iter().any(|a| a == "--tools="));
        assert!(!args.iter().any(|a| a == "--append-system-prompt-file"));
        let builder = LaunchOptions {
            append_system_prompt_file: Some(PathBuf::from("/tmp/rules.md")),
            ..LaunchOptions::default()
        };
        assert!(
            builder
                .args()
                .windows(2)
                .any(|w| w == ["--append-system-prompt-file", "/tmp/rules.md"])
        );
        assert!(args.iter().any(|a| a == "--disallowedTools=Bash,Edit,Read"));

        let read_only = LaunchOptions {
            permission_mode: Some(PermissionMode::Default),
            disallow_skip_permissions: true,
            builtin_tools: Some(vec!["Read".into(), "Grep".into(), "Glob".into()]),
            disallowed_tools: vec!["Bash".into(), "Edit".into()],
            ..LaunchOptions::default()
        };
        let ro_args = read_only.args();
        assert!(ro_args.iter().any(|a| a == "--tools=Read,Grep,Glob"));
        assert!(ro_args.iter().any(|a| a == "--disallowedTools=Bash,Edit"));
        assert!(!ro_args.iter().any(|a| a == "--no-session-persistence"));

        let private = LaunchOptions {
            no_session_persistence: true,
            ..LaunchOptions::default()
        };
        assert!(
            private
                .args()
                .iter()
                .any(|a| a == "--no-session-persistence")
        );
    }
}
