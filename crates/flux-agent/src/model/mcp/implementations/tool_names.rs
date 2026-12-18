//! The server's name and the qualified names of its tools in Claude's and ACP's conventions.

/// Server name registered with every agent.
pub const SERVER: &str = "flux";

/// Longest combined tool name (`mcp__flux__...`) permitted by provider APIs.
pub const MAX_TOOL_NAME: usize = 64;

/// Claude's qualified MCP tool name: `mcp__flux__get_diagnostics`.
pub fn claude_tool_name(tool: &str) -> String {
    format!("mcp__{SERVER}__{tool}")
}

/// ACP / Antigravity's qualified MCP tool name: `mcp_flux_get_diagnostics`.
pub fn acp_tool_name(tool: &str) -> String {
    format!("mcp_{SERVER}_{tool}")
}

/// Extracts the Flux tool name from either Claude's (`mcp__flux__<tool>`) or ACP's
/// (`mcp_flux_<tool>`) qualified naming.
pub fn flux_tool(name: &str) -> Option<&str> {
    name.strip_prefix("mcp__")
        .and_then(|rest| rest.strip_prefix(SERVER))
        .and_then(|rest| rest.strip_prefix("__"))
        .or_else(|| {
            name.strip_prefix("mcp_")
                .and_then(|rest| rest.strip_prefix(SERVER))
                .and_then(|rest| rest.strip_prefix('_'))
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_flux_tool_from_both_naming_conventions() {
        assert_eq!(
            flux_tool("mcp__flux__get_diagnostics"),
            Some("get_diagnostics")
        );
        assert_eq!(
            flux_tool("mcp_flux_get_diagnostics"),
            Some("get_diagnostics")
        );
        assert_eq!(flux_tool("mcp_other_tool"), None);
        assert_eq!(flux_tool("read_file"), None);
    }
}
