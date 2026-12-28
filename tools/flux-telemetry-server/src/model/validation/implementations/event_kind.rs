use crate::api::{Arch, EventKind, OperatingSystem};

use super::super::enums::event_category::EventCategory;

/// Returns the canonical wire string for an `EventKind`.
pub fn event_kind_as_str(kind: EventKind) -> &'static str {
    match kind {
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
        | EventKind::TimeOther => EventCategory::TimeBucket,
        EventKind::Crash | EventKind::CliError => EventCategory::Error,
        EventKind::AgentClaude
        | EventKind::AgentGemini
        | EventKind::AgentChatgpt
        | EventKind::AgentOther
        | EventKind::Subagent
        | EventKind::BoardShow
        | EventKind::BoardSave
        | EventKind::FlowSuccess
        | EventKind::FlowFail
        | EventKind::FlowTaint
        | EventKind::FlowRemote
        | EventKind::RegionBlock
        | EventKind::PluginOfficial => EventCategory::Feature,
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
