use serde::{Deserialize, Serialize};

/// Where the text of other people in a chat came from. The names are for the user: what the agent is
/// told comes from [`TaintSource::for_agent`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TaintSource {
    /// A web page or a web search.
    Web,
    /// A plugin's tool: a ticket, a message. The plugin's name.
    Plugin(String),
    /// The page of a local site open in Flux.
    Page,
    /// A server of the user's own tools, by its name.
    Server(String),
    /// A tool of the agent that Flux doesn't know or can't look into: whose text it shows can't be
    /// told. Its name.
    Tool(String),
    /// What was in the conversation before can't be read, so it isn't known whether it had any.
    Unread,
    /// Another agent that has read such text, by its chat's title.
    Agent(String),
}
