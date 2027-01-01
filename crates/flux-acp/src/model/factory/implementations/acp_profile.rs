use std::time::Duration;

use flux_agent::config::{SettingField, SettingKind};
use flux_agent::types::{AgentDescriptor, AgentIcon, AgentId, Capabilities, InstallOption};

use crate::cli::AGY_PATH_ENV;
use crate::model::factory::AcpProfile;
use crate::protocol::{gemini_default_efforts, gemini_default_modes};

/// Stable agent identifier for Google Gemini via Antigravity CLI (`agy acp`).
pub const GEMINI_AGENT_ID: &str = "gemini";

impl AcpProfile {
    /// Built-in profile for Google Gemini via Antigravity CLI (`agy acp`).
    pub fn gemini() -> Self {
        #[cfg(not(windows))]
        let binary_names = vec!["agy".into()];
        #[cfg(windows)]
        let binary_names = vec!["agy.exe".into(), "agy.cmd".into(), "agy".into()];

        #[cfg(not(windows))]
        let install_commands = vec![InstallOption {
            label: "Native installer".into(),
            command: "curl -fsSL https://antigravity.google/install.sh | bash".into(),
        }];
        #[cfg(windows)]
        let install_commands = vec![InstallOption {
            label: "Native installer".into(),
            command: "irm https://antigravity.google/install.ps1 | iex".into(),
        }];

        Self {
            descriptor: AgentDescriptor {
                id: AgentId::from(GEMINI_AGENT_ID),
                name: "Gemini".into(),
                full_name: "Google Gemini".into(),
                cli_label: "Antigravity CLI".into(),
                icon: AgentIcon::Gemini,
                brand_color: 0x4E8CF7,
                process_names: vec!["agy".into()],
                default_blocked_countries: vec!["RU".into()],
                install_commands,
                docs_url: Some("https://antigravity.google/docs/cli/acp/".into()),
            },
            capabilities: Capabilities {
                rate_limits: true,
                context_usage: true,
                edit_diff_before_accept: false,
                edit_and_resend: false,
                file_rollback: true,
                live_subagents: false,
                shell_context_without_turn: false,
                post_edit_diagnostics_hook: false,
                questions: true,
                plan_approval: false,
                tasks: true,
                background_tasks: false,
                images: true,
                history: true,
                delete_session: true,
                rename_session: false,
                open_in_terminal: true,
                one_shot_ask: true,
                mcp_tools: true,
                mid_turn_steer: true,
                reads_with_shell: false,
            },
            settings_schema: vec![
                SettingField {
                    key: "sandbox".into(),
                    label: "Run commands in terminal sandbox".into(),
                    description: Some("Passes --sandbox to agy acp.".into()),
                    kind: SettingKind::Bool { default: false },
                },
                SettingField {
                    key: "disable_telemetry".into(),
                    label: "Disable telemetry".into(),
                    description: Some("Passes --disable-telemetry to agy acp.".into()),
                    kind: SettingKind::Bool { default: false },
                },
                SettingField {
                    key: "skip_permissions".into(),
                    label: "Skip permission prompts".into(),
                    description: Some("Passes --dangerously-skip-permissions to agy acp.".into()),
                    kind: SettingKind::Bool { default: false },
                },
            ],
            binary_names,
            path_env: Some(AGY_PATH_ENV.into()),
            acp_args: vec!["acp".into()],
            login_args: vec!["--login".into()],
            default_modes: gemini_default_modes(),
            default_efforts: gemini_default_efforts(),
            antigravity_cli: true,
            // `timeoutSeconds` of an MCP server, https://antigravity.google/docs/mcp: ACP has no
            // field for another one.
            tool_call_limit: Some(Duration::from_secs(180)),
            mcp_bridge_override: None,
        }
    }
}
