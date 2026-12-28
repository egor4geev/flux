use serde::{Deserialize, Serialize};

/// Strictly closed set of allowed telemetry event kinds (ADR-049).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EventKind {
    TimeEditor,
    TimeChat,
    TimeGit,
    TimeBoard,
    TimeFlow,
    TimeTerminal,
    TimeOther,
    AgentClaude,
    AgentGemini,
    AgentChatgpt,
    AgentOther,
    Subagent,
    BoardShow,
    BoardSave,
    FlowSuccess,
    FlowFail,
    FlowTaint,
    FlowRemote,
    RegionBlock,
    PluginOfficial,
    Crash,
    CliError,
}
