/// Network proxy configuration for an agent (used both for launching the agent process and for
/// checking the country of its outbound IP route).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum ProxyConfig {
    /// Inherit the system / environment proxy (and the CLI's own proxy config if any).
    #[default]
    System,
    /// Explicit proxy URL (`"http://127.0.0.1:7890"`, `"socks5://127.0.0.1:1080"`).
    Custom(String),
    /// Direct connection, clearing inherited proxy environment variables for the agent process.
    Direct,
}
