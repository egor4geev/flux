//! Settings → Plugins (stage 8, ADR-029), as Plugins in JetBrains IDEs: the installed plugins —
//! bundled, downloaded, under development — with their details (description, permissions, what
//! they add, the log), turning them on and off without a restart, removing them, and «Install
//! Plugin from Disk…» with a question about the plugin's permissions.
//!
//! The page is a list on the left (a search field, the plugins in groups, a switch on each) and
//! the selected plugin on the right: who made it, its buttons, and tabs — Overview, Permissions,
//! Contributions, Log. The gear menu installs a plugin from a folder (under development: Flux
//! builds it with cargo and reloads it when it changes) or an archive, and reloads the plugins
//! under development.
//!
//! Stage 8.3: two tabs at the top, as in JetBrains IDEs — Marketplace (the catalog,
//! [`crate::catalog`]) and Installed (the list above). An installed plugin the catalog has a
//! newer version of offers «Update to …», and the list says how many updates there are, with
//! «Update All»; the Contributions tab lists the languages, language servers, themes and icon sets
//! a plugin brings, and what of them couldn't be read. Flux Themes is part of Flux: it can't be
//! turned off (Flux needs a theme).

/// The structs, one per file.
mod structs {
    pub(super) mod open_menu;
    pub(super) mod plugin_manager;
}
/// Methods, trait implementations and free functions.
mod implementations {
    pub(super) mod contributions;
    pub(super) mod details;
    pub(crate) mod feedback;
    pub(super) mod groups;
    pub(super) mod installation;
    pub(super) mod log;
    pub(super) mod navigation;
    mod plugin_manager;
    pub(super) mod status;
}

pub use crate::api::PluginManagerEvent;
use implementations::contributions::{contribution_row, contribution_section};
pub(crate) use implementations::contributions::{contribution_sections, contributions_list};
pub(crate) use implementations::details::permissions_view;
pub(crate) use implementations::feedback;
use implementations::groups::broken_row;
pub use implementations::installation::*;
use implementations::log::log_line;
pub use implementations::navigation::init;
pub(crate) use implementations::navigation::{SelectNext, SelectPrevious};
pub(crate) use implementations::status::{code_text, dot_separated, facts_view};
use implementations::status::{permission_row, plugin_icon, status_line};
use structs::open_menu::OpenMenu;
pub use structs::plugin_manager::PluginManager;
