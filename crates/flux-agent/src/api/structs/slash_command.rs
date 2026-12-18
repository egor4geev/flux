/// A slash command or skill advertised by the agent.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SlashCommand {
    /// Command name without leading `/` (e.g. `"compact"`, `"plan"`).
    pub name: String,
    pub description: String,
    pub argument_hint: Option<String>,
    pub aliases: Vec<String>,
    pub builtin: bool,
}
