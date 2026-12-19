use gpui::{Entity, WeakEntity};

use crate::agents::ClaudeStore;
use crate::editor::lsp::LspStore;
use crate::plugins::PluginStore;
use crate::workspace::Workspace;

/// What Settings work with: the window's language servers and plugins, and the window itself
/// (the plugin manager's install flow).
pub(in crate::frame::ui::settings_view) struct Handles {
    pub(in crate::frame::ui::settings_view) lsp: WeakEntity<LspStore>,
    pub(in crate::frame::ui::settings_view) workspace: WeakEntity<Workspace>,
    pub(in crate::frame::ui::settings_view) plugins: Entity<PluginStore>,
    /// The window's Claude Code: the CLI found, its version and account.
    pub(in crate::frame::ui::settings_view) claude: Entity<ClaudeStore>,
}
