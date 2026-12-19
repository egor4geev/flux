use flux_plugin::catalog::Category;
use gpui::{Entity, FocusHandle, SharedString, Subscription, WeakEntity};

use crate::base::input::TextInput;
use crate::plugins::PluginStore;
use crate::plugins::model::catalog::Tab;
use crate::workspace::Workspace;

/// The Marketplace tab of Settings → Plugins.
pub struct PluginCatalog {
    pub(in crate::plugins::ui::catalog) plugins: Entity<PluginStore>,
    pub(in crate::plugins::ui::catalog) workspace: WeakEntity<Workspace>,
    pub(in crate::plugins::ui::catalog) search: Entity<TextInput>,
    pub(in crate::plugins::ui::catalog) category: Option<Category>,
    pub(in crate::plugins::ui::catalog) selected: Option<SharedString>,
    pub(in crate::plugins::ui::catalog) tab: Tab,
    /// A scenario's plugin to install once the catalog has it (`FLUX_SCENARIO_CATALOG_INSTALL`).
    #[cfg(feature = "scenario")]
    pub(in crate::plugins::ui::catalog) scenario_install: Option<String>,
    pub(in crate::plugins::ui::catalog) focus_handle: FocusHandle,
    pub(in crate::plugins::ui::catalog) _subscriptions: Vec<Subscription>,
}
