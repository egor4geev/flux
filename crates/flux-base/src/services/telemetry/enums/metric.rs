/// Strictly closed set of anonymous product telemetry metrics (v1 + v2, ADR-049).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Metric {
    // Active time buckets (60s pulse while focused)
    TimeEditor,
    TimeChat,
    TimeGit,
    TimeBoard,
    TimeFlow,
    TimeTerminal,
    TimeDebugRun,
    TimeOther,

    // Activation funnel (one-time per install)
    AppFirstLaunch,
    OnboardingCompleted,
    OnboardingSkipped,
    FirstProjectOpened,
    FirstAgentConnected,
    FirstAgentTurnCompleted,
    FirstBoardShown,
    FirstDiffReviewed,
    FirstCommitMade,
    FirstRunOrDebug,

    // Session & updates
    SessionStart,
    SessionDurationBucket,
    UpdateApplied,

    // Agents & chat
    AgentClaude,
    AgentGemini,
    AgentChatgpt,
    AgentOther,
    Subagent,
    AgentInterrupt,
    EditAccept,
    EditRollback,

    // Boards & Git
    BoardShow,
    BoardSave,
    BoardLivePreview,
    BoardInspectorSend,
    BoardNetworkAllow,
    GitCommit,
    GitPush,
    GitMerge,

    // Automations (Flows)
    FlowSuccess,
    FlowFail,
    FlowTaint,
    FlowRemote,

    // Run / Test / DAP (0.12.0)
    RunLaunchHuman,
    RunLaunchAgent,
    TestRunHuman,
    TestRunAgent,
    TestSendToAgent,
    DebugLaunchHuman,
    DebugLaunchAgent,

    // Performance buckets
    StartupMsBucket,
    PeakRamBucket,

    // Misc & categorized errors
    RegionBlock,
    PluginOfficial,
    Crash,
    CliError,
}
