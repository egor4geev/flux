use flux_plugin::log::LogLine;
use gpui::{Entity, FocusHandle, SharedString, Subscription, UniformListScrollHandle, WeakEntity};

use crate::base::input::TextInput;
use crate::plugins::PluginStore;
use crate::plugins::catalog::PluginCatalog;
use crate::plugins::model::manager::{Page, Tab};
use crate::plugins::ui::manager::OpenMenu;
use crate::workspace::Workspace;

/// The Plugins page of Settings.
pub struct PluginManager {
    pub(in crate::plugins::ui::manager) plugins: Entity<PluginStore>,
    pub(in crate::plugins::ui::manager) workspace: WeakEntity<Workspace>,
    /// Marketplace or Installed.
    pub(in crate::plugins::ui::manager) page: Page,
    /// The Marketplace, made when first shown.
    pub(in crate::plugins::ui::manager) catalog: Option<Entity<PluginCatalog>>,
    pub(in crate::plugins::ui::manager) search: Entity<TextInput>,
    /// The plugin shown on the right, by id.
    pub(in crate::plugins::ui::manager) selected: Option<SharedString>,
    pub(in crate::plugins::ui::manager) tab: Tab,
    /// The lines of the shown log, for its list; new ones scroll it to the bottom.
    pub(in crate::plugins::ui::manager) log_lines: Vec<LogLine>,
    pub(in crate::plugins::ui::manager) log_scroll: UniformListScrollHandle,
    /// The gear menu.
    pub(in crate::plugins::ui::manager) menu: Option<OpenMenu>,
    pub(in crate::plugins::ui::manager) focus_handle: FocusHandle,
    pub(in crate::plugins::ui::manager) _subscriptions: Vec<Subscription>,
}
