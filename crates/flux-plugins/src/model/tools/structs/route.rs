use std::sync::Arc;

use crate::model::tools::{RouteOwner, RouteTarget};

pub(in crate::model::tools) struct Route {
    pub(in crate::model::tools) target: RouteTarget,
    pub(in crate::model::tools) owner: RouteOwner,
    pub(in crate::model::tools) plugin: Arc<str>,
    /// The manifest's tool name (`"send_message"`, `"add_comment"`): matches the per-tool
    /// confirmation switch in `settings.json`.
    pub(in crate::model::tools) tool: String,
    /// Whether this tool's output can contain untrusted text authored by another person.
    pub(in crate::model::tools) foreign_text: bool,
}
