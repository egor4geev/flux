use serde::Deserialize;

/// A tool for Claude (API 0.5, `[[tools]]`): Flux adds it to its MCP server `flux`, and a call
/// comes to the plugin's instance of the session's window as `tool-called`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct ClaudeToolSpec {
    /// Lowercase letters, digits and `_`, up to 40: "read_chat". Claude sees it with the plugin's
    /// prefix (`mcp__flux__fluxgram_read_chat`).
    pub name: String,
    /// For people (translated by the plugin's locales): the step in Claude's chat, the install
    /// question — "Read a chat".
    pub title: String,
    /// For Claude, in English: what the tool does, when to use it, what it returns.
    pub description: String,
    /// The JSON schema of the arguments: a file in the plugin's folder; none — no arguments.
    pub schema: Option<String>,
    /// The tool changes something (sends a message): the plugin asks the user with its card
    /// (`tools.confirm`) before it acts.
    #[serde(default)]
    pub write: bool,
    /// Name of the JSON argument carrying the destination/target identifier (API 0.8, e.g.
    /// `"chat"` or `"key"`). Used by Flux to pin read tools in tainted automation sessions and
    /// verify outbound write targets.
    #[serde(default)]
    pub target_arg: Option<String>,
    /// Whether this tool returns text authored by another person (API 0.8). Fails closed:
    /// `None` defaults to `true` for read tools (`!write`) and `false` for write tools.
    #[serde(default)]
    pub foreign_text: Option<bool>,
    /// The tool's question can't be turned off (API 0.12): Settings has no switch for it, and an
    /// automation doesn't answer it for the person — there the tool isn't offered.
    #[serde(default)]
    pub always_ask: bool,
}
