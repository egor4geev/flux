//! The `initialize` control request and the hooks it registers.

use std::time::Duration;

use flux_agent::mcp;
use serde_json::json;

use crate::protocol::HostRequest;

/// The PostToolUse hook registered in `initialize`: delivers user-modified edit notes and new LSP
/// diagnostics back to Claude after Edit/MultiEdit/Write.
pub const EDIT_HOOK: &str = "flux-edit";

/// Timeout advertised to the CLI for [`EDIT_HOOK`].
pub const EDIT_HOOK_TIMEOUT: Duration = Duration::from_secs(30);

/// The PreToolUse hook that auto-allows Flux's own MCP server tools (`mcp__flux__*`).
pub const TOOLS_HOOK: &str = "flux-tools";

/// Builds the `initialize` control request for Claude Code in host mode.
pub fn initialize_request(enable_mcp: bool) -> HostRequest {
    let mut fields = json!({
        "hooks": {
            "PostToolUse": [{
                "matcher": "Edit|MultiEdit|Write",
                "hookCallbackIds": [EDIT_HOOK],
                "timeout": EDIT_HOOK_TIMEOUT.as_secs(),
            }],
        },
    });
    if enable_mcp {
        fields["sdkMcpServers"] = json!([mcp::SERVER]);
        fields["hooks"]["PreToolUse"] = json!([{
            "matcher": format!("{}.*", mcp::claude_tool_name("")),
            "hookCallbackIds": [TOOLS_HOOK],
        }]);
    }
    HostRequest::Initialize(fields)
}
