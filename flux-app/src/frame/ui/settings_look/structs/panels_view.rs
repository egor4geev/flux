use std::collections::HashMap;

use gpui::{Entity, FocusHandle, Pixels, Point, SharedString, Subscription};

use crate::base::context_menu::ContextMenu;
use crate::frame::ui::settings_look::DeskDrop;
use crate::plugins::PluginStore;

/// Settings → Panels: the scheme of the window with the tools and the indicators, what a project opens
/// with, the places of the tools, the status bar.
pub(in crate::frame::ui) struct PanelsView {
    pub(in crate::frame::ui::settings_look) plugins: Entity<PluginStore>,
    /// The focus of each tool and indicator, by its key: it stays with it wherever it goes.
    pub(in crate::frame::ui::settings_look) focuses: HashMap<SharedString, FocusHandle>,
    /// What is dragged, by its key, and where it would land.
    pub(in crate::frame::ui::settings_look) dragged: Option<SharedString>,
    pub(in crate::frame::ui::settings_look) drop: Option<DeskDrop>,
    /// The menu of a tool's places.
    pub(in crate::frame::ui::settings_look) menu:
        Option<(Entity<ContextMenu>, Point<Pixels>, Subscription)>,
    pub(in crate::frame::ui::settings_look) _subscriptions: Vec<Subscription>,
}
