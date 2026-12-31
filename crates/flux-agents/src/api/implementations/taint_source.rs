use crate::api::TaintSource;

impl TaintSource {
    /// Where the text came from, for the agent.
    pub fn for_agent(&self) -> String {
        match self {
            Self::Web => "a web page".into(),
            Self::Plugin(name) => format!("the {name} plugin"),
            Self::Page => "a page of the local preview".into(),
            Self::Server(name) => format!("the MCP server {name}"),
            Self::Agent(title) => format!("the agent “{title}”, which had read such text"),
        }
    }
}
