/// What a row of a picker's menu does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::ui::composer) enum MenuPick {
    Files,
    EditorSelection,
    ProjectFile,
    Agent(String),
    Model(String),
    Effort(String),
    AgentSettings,
    Mode(String),
    /// Bypass permissions, confirmed.
    TurnOn(String),
    Nothing,
}
