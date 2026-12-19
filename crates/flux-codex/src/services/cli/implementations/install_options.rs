//! The ways to install the CLI offered when it isn't found.

use flux_agent::InstallOption;

/// Platform-appropriate installation commands shown in Welcome and Settings.
pub fn install_commands() -> Vec<InstallOption> {
    #[cfg(not(windows))]
    {
        vec![
            InstallOption {
                label: "Homebrew".into(),
                command: "brew install --cask codex".into(),
            },
            InstallOption {
                label: "Native installer".into(),
                command: "curl -fsSL https://chatgpt.com/codex/install.sh | sh".into(),
            },
            InstallOption {
                label: "npm".into(),
                command: "npm install -g @openai/codex".into(),
            },
        ]
    }
    #[cfg(windows)]
    {
        vec![
            InstallOption {
                label: "Native installer".into(),
                command: "powershell -ExecutionPolicy ByPass -c \"irm https://chatgpt.com/codex/install.ps1 | iex\"".into(),
            },
            InstallOption {
                label: "npm".into(),
                command: "npm install -g @openai/codex".into(),
            },
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn install_commands_are_non_empty() {
        let cmds = install_commands();
        assert!(!cmds.is_empty());
        assert!(
            cmds.iter()
                .all(|c| !c.label.is_empty() && !c.command.is_empty())
        );
    }
}
