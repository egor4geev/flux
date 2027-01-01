use crate::api::{Arch, EventKind, OperatingSystem};

use super::super::enums::event_category::EventCategory;

/// Returns the canonical wire string for an `EventKind`.
pub fn event_kind_as_str(kind: EventKind) -> &'static str {
    match kind {
        EventKind::TimeDebugRun => "time_debug_run",
        EventKind::AppFirstLaunch => "app_first_launch",
        EventKind::OnboardingCompleted => "onboarding_completed",
        EventKind::OnboardingSkipped => "onboarding_skipped",
        EventKind::FirstProjectOpened => "first_project_opened",
        EventKind::FirstAgentConnected => "first_agent_connected",
        EventKind::FirstAgentTurnCompleted => "first_agent_turn_completed",
        EventKind::FirstBoardShown => "first_board_shown",
        EventKind::FirstDiffReviewed => "first_diff_reviewed",
        EventKind::FirstCommitMade => "first_commit_made",
        EventKind::FirstRunOrDebug => "first_run_or_debug",
        EventKind::SessionStart => "session_start",
        EventKind::SessionDurationBucket => "session_duration_bucket",
        EventKind::UpdateApplied => "update_applied",
        EventKind::AgentInterrupt => "agent_interrupt",
        EventKind::EditAccept => "edit_accept",
        EventKind::EditRollback => "edit_rollback",
        EventKind::BoardLivePreview => "board_live_preview",
        EventKind::BoardInspectorSend => "board_inspector_send",
        EventKind::BoardNetworkAllow => "board_network_allow",
        EventKind::GitCommit => "git_commit",
        EventKind::GitPush => "git_push",
        EventKind::GitMerge => "git_merge",
        EventKind::RunLaunchHuman => "run_launch_human",
        EventKind::RunLaunchAgent => "run_launch_agent",
        EventKind::TestRunHuman => "test_run_human",
        EventKind::TestRunAgent => "test_run_agent",
        EventKind::TestSendToAgent => "test_send_to_agent",
        EventKind::DebugLaunchHuman => "debug_launch_human",
        EventKind::DebugLaunchAgent => "debug_launch_agent",
        EventKind::StartupMsBucket => "startup_ms_bucket",
        EventKind::PeakRamBucket => "peak_ram_bucket",
        EventKind::TimeEditor => "time_editor",
        EventKind::TimeChat => "time_chat",
        EventKind::TimeGit => "time_git",
        EventKind::TimeBoard => "time_board",
        EventKind::TimeFlow => "time_flow",
        EventKind::TimeTerminal => "time_terminal",
        EventKind::TimeOther => "time_other",
        EventKind::AgentClaude => "agent_claude",
        EventKind::AgentGemini => "agent_gemini",
        EventKind::AgentChatgpt => "agent_chatgpt",
        EventKind::AgentOther => "agent_other",
        EventKind::Subagent => "subagent",
        EventKind::BoardShow => "board_show",
        EventKind::BoardSave => "board_save",
        EventKind::FlowSuccess => "flow_success",
        EventKind::FlowFail => "flow_fail",
        EventKind::FlowTaint => "flow_taint",
        EventKind::FlowRemote => "flow_remote",
        EventKind::RegionBlock => "region_block",
        EventKind::PluginOfficial => "plugin_official",
        EventKind::Crash => "crash",
        EventKind::CliError => "cli_error",
    }
}

/// Classifies an event kind into its daily aggregate table category.
pub fn event_category(kind: EventKind) -> EventCategory {
    match kind {
        EventKind::TimeEditor
        | EventKind::TimeChat
        | EventKind::TimeGit
        | EventKind::TimeBoard
        | EventKind::TimeFlow
        | EventKind::TimeTerminal
        | EventKind::TimeDebugRun
        | EventKind::TimeOther => EventCategory::TimeBucket,
        EventKind::Crash | EventKind::CliError => EventCategory::Error,
        _ => EventCategory::Feature,
    }
}

/// Returns the canonical wire string for an `OperatingSystem`.
pub fn os_as_str(os: OperatingSystem) -> &'static str {
    match os {
        OperatingSystem::Macos => "macos",
        OperatingSystem::Windows => "windows",
        OperatingSystem::Linux => "linux",
    }
}

/// Returns the canonical wire string for an `Arch`.
pub fn arch_as_str(arch: Arch) -> &'static str {
    match arch {
        Arch::Aarch64 => "aarch64",
        Arch::X86_64 => "x86_64",
    }
}
