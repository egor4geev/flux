use std::cell::Cell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::SystemTime;

use flux_base::telemetry::TelemetryStatus;
use gpui::{
    AnyView, Entity, FocusHandle, ScrollHandle, SharedString, Subscription, Task, WeakEntity,
};

use crate::agents::AgentStore;
use crate::app::diagnostics::Checks;
use crate::base::components as ui;
use crate::base::input::TextInput;
use crate::base::params::Query;
use crate::editor::lsp::LspStore;
use crate::frame::model::settings_view::Section;
use crate::frame::ui::membership::MembershipCard;
use crate::frame::ui::settings_view::{Job, ServerRow};
use crate::plugins::PluginStore;
use crate::workspace::Workspace;

pub struct SettingsView {
    pub(in crate::frame::ui::settings_view) focus_handle: FocusHandle,
    pub(in crate::frame::ui::settings_view) section: Section,
    /// The sidebar with the search field: the arrows walk through the pages while it has the focus.
    pub(in crate::frame::ui::settings_view) nav_focus: FocusHandle,
    pub(in crate::frame::ui::settings_view) nav_scroll: ScrollHandle,
    /// The open page's row comes into view once the sidebar is laid out.
    pub(in crate::frame::ui::settings_view) reveal: bool,
    pub(in crate::frame::ui::settings_view) search: Entity<TextInput>,
    /// As of the last frame.
    pub(in crate::frame::ui::settings_view) search_focused: bool,
    /// What is looked for; empty — the page is shown.
    pub(in crate::frame::ui::settings_view) query: Query,
    /// The answer the keyboard is at, among all of them.
    pub(in crate::frame::ui::settings_view) chosen: usize,
    /// The arrows chose another answer: it comes into view when it is laid out.
    pub(in crate::frame::ui::settings_view) follow_chosen: Rc<Cell<bool>>,
    /// Only the changed parameters are shown, of all the pages.
    pub(in crate::frame::ui::settings_view) only_changed: bool,
    /// Where the pages are scrolled to.
    pub(in crate::frame::ui::settings_view) scrolls: HashMap<Section, ScrollHandle>,
    /// Where the found and the changed parameters are.
    pub(in crate::frame::ui::settings_view) list_scroll: ScrollHandle,
    /// The open page is in sight: nothing covers it.
    pub(in crate::frame::ui::settings_view) shown: bool,
    /// The window's language servers: restarted after an install or update, stopped on delete.
    pub(in crate::frame::ui::settings_view) store: WeakEntity<LspStore>,
    /// The window's plugins: the manager and the plugins' pages follow them.
    pub(in crate::frame::ui::settings_view) plugins: Entity<PluginStore>,
    pub(in crate::frame::ui::settings_view) workspace: WeakEntity<Workspace>,
    /// The place on the page a link asked for: a parameter's id, on Plugins a plugin's. The page takes
    /// it once it is there.
    pub(in crate::frame::ui::settings_view) target: Option<SharedString>,
    /// The pages with views of their own, made when first shown and kept while Settings are open.
    pub(in crate::frame::ui::settings_view) views: HashMap<Section, AnyView>,
    pub(in crate::frame::ui::settings_view) servers: Vec<ServerRow>,
    /// Operations in progress or failed, by server name.
    pub(in crate::frame::ui::settings_view) jobs: HashMap<String, Job>,
    /// The user's settings of servers the rows were made with (`lsp` in `settings.json`).
    pub(in crate::frame::ui::settings_view) user_servers:
        serde_json::Map<String, serde_json::Value>,
    /// The window's agents store.
    pub(in crate::frame::ui::settings_view) claude: Entity<AgentStore>,
    /// The agent whose page shows the proxy field while no address is saved yet (its own proxy is
    /// chosen, the field empty or not an address).
    pub(in crate::frame::ui::settings_view) custom_proxy_for: Option<String>,
    /// When About → Copy was last clicked: it says «Copied» for a moment.
    pub(in crate::frame::ui::settings_view) about_copied: ui::Copied,
    /// System → Status in Flux.
    pub(in crate::frame::ui::settings_view) membership: Entity<MembershipCard>,
    /// When System → Telemetry → Copy ID was last clicked: it says «Copied» for a moment.
    pub(in crate::frame::ui::settings_view) telemetry_copied: ui::Copied,
    /// Cached telemetry snapshot refreshed on section open, settings changes, toggle, and ID reset.
    pub(in crate::frame::ui::settings_view) telemetry_status: Option<TelemetryStatus>,
    /// Prevents opening the scenario telemetry modal more than once.
    #[cfg(feature = "scenario")]
    pub(in crate::frame::ui::settings_view) telemetry_modal_opened: bool,
    /// What Diagnostics asked by itself.
    pub(in crate::frame::ui::settings_view) checks: Checks,
    /// The crash reports beside the log, read when Diagnostics are first shown.
    pub(in crate::frame::ui::settings_view) crashes: Option<Vec<(SystemTime, PathBuf)>>,
    pub(in crate::frame::ui::settings_view) _tasks: Vec<Task<()>>,
    /// Redraws Claude Code's page every second: when the country was checked.
    pub(in crate::frame::ui::settings_view) _clock: Task<()>,
    pub(in crate::frame::ui::settings_view) _subscriptions: Vec<Subscription>,
}
