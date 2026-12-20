use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use gpui::{Entity, FocusHandle, ScrollHandle, SharedString, Subscription, Task, WeakEntity};

use crate::agents::ClaudeStore;
use crate::app::memory_settings::MemorySettingsPage;
use crate::app::update_settings::UpdatesSettingsPage;
use crate::base::components as ui;
use crate::base::input::TextInput;
use crate::editor::lsp::LspStore;
use crate::editor::settings::EditorSettingsPage;
use crate::frame::appearance_settings::AppearancePage;
use crate::frame::model::settings_view::Section;
use crate::frame::ui::settings_view::{Job, ServerRow};
use crate::plugins::PluginStore;
use crate::plugins::manager::PluginManager;
use crate::plugins::settings::PluginSettingsPage;
use crate::workspace::Workspace;

pub struct SettingsView {
    pub(in crate::frame::ui::settings_view) focus_handle: FocusHandle,
    pub(in crate::frame::ui::settings_view) section: Section,
    /// The sidebar, when its rows don't fit (a small window, many plugins' pages): the row chosen
    /// comes into view.
    pub(in crate::frame::ui::settings_view) sidebar_scroll: ScrollHandle,
    /// The sidebar's row to bring into view once the sidebar is laid out: before its first frame
    /// the scroll doesn't know its size and drops the request.
    pub(in crate::frame::ui::settings_view) reveal: Option<usize>,
    /// The window's language servers: restarted after an install or update, stopped on delete.
    pub(in crate::frame::ui::settings_view) store: WeakEntity<LspStore>,
    /// The window's plugins: the manager and the plugins' pages follow them.
    pub(in crate::frame::ui::settings_view) plugins: Entity<PluginStore>,
    pub(in crate::frame::ui::settings_view) workspace: WeakEntity<Workspace>,
    /// The Plugins page, made when first shown.
    pub(in crate::frame::ui::settings_view) manager: Option<Entity<PluginManager>>,
    /// The plugin selected on the Plugins page when it is first shown.
    pub(in crate::frame::ui::settings_view) initial_plugin: Option<SharedString>,
    /// The pages of the plugins' settings, made when first shown, by plugin id.
    pub(in crate::frame::ui::settings_view) plugin_pages:
        HashMap<SharedString, Entity<PluginSettingsPage>>,
    /// The pages of Appearance, made when first shown.
    pub(in crate::frame::ui::settings_view) appearance: Option<Entity<AppearancePage>>,
    /// Settings → Editor (part 10.5), made when first shown.
    pub(in crate::frame::ui::settings_view) editor: Option<Entity<EditorSettingsPage>>,
    /// Settings → Updates (part 10.8), made when first shown.
    pub(in crate::frame::ui::settings_view) updates: Option<Entity<UpdatesSettingsPage>>,
    /// Settings → Memory (release 0.9.0), made when first shown; it refreshes only while shown.
    pub(in crate::frame::ui::settings_view) memory: Option<Entity<MemorySettingsPage>>,
    pub(in crate::frame::ui::settings_view) servers: Vec<ServerRow>,
    /// Operations in progress or failed, by server name.
    pub(in crate::frame::ui::settings_view) jobs: HashMap<String, Job>,
    /// The user's settings of servers the rows were made with (`lsp` in `settings.json`).
    pub(in crate::frame::ui::settings_view) user_servers:
        serde_json::Map<String, serde_json::Value>,
    /// The window's agents store.
    pub(in crate::frame::ui::settings_view) claude: Entity<ClaudeStore>,
    /// Currently drilled-in agent ID inside Settings → Agents (`None` = Agents overview).
    pub(in crate::frame::ui::settings_view) selected_agent: Option<String>,
    /// Selected agent's additional CLI arguments, as the user types them.
    pub(in crate::frame::ui::settings_view) claude_args: Entity<TextInput>,
    /// Selected agent's blocked countries, as the user types them.
    pub(in crate::frame::ui::settings_view) countries: Entity<TextInput>,
    /// Selected agent's custom proxy URL, as the user types it.
    pub(in crate::frame::ui::settings_view) agent_proxy: Entity<TextInput>,
    /// The agent whose page shows the proxy field while no address is saved yet (the custom pill
    /// chosen, the field empty or not an address).
    pub(in crate::frame::ui::settings_view) custom_proxy_for: Option<String>,
    /// Saves the typed proxy address after a pause (`PROXY_COMMIT_DELAY`).
    pub(in crate::frame::ui::settings_view) proxy_commit: Option<Task<()>>,
    /// When About → Copy was last clicked: it says «Copied» for a moment.
    pub(in crate::frame::ui::settings_view) about_copied: ui::Copied,
    /// Where the segments of each segmented choice were drawn — a notification group's display, a
    /// default of Claude's new sessions — by the group's key or the choice's id: the chosen one's
    /// pill glides between them.
    pub(in crate::frame::ui::settings_view) display_choices:
        RefCell<HashMap<String, Rc<ui::Segments>>>,
    pub(in crate::frame::ui::settings_view) _tasks: Vec<Task<()>>,
    /// Redraws Claude Code's page every second: when the country was checked.
    pub(in crate::frame::ui::settings_view) _clock: Task<()>,
    pub(in crate::frame::ui::settings_view) _subscriptions: Vec<Subscription>,
}
