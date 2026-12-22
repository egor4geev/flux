//! A tool call waiting for the user's permission, as Flux's card shows it.

#[derive(Debug, Clone, PartialEq)]
pub struct PermissionRequest {
    /// The title as Flux's card has it: «Claude хочет выполнить команду».
    pub title: String,
    /// The tool: "Bash", "Edit", "WebFetch", "mcp__…".
    pub tool: String,
    /// What the title is about: the command, the file, the URL; none when the title says it all.
    pub subject: Option<String>,
    /// An edit's change: a unified diff, as short as the card's.
    pub diff: Option<String>,
    /// The ways to allow beyond «once» the card offers, by (id, label): «Разрешать в этой сессии»,
    /// «Разрешить и больше не спрашивать: git push».
    pub choices: Vec<(String, String)>,
}
