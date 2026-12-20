//! `links` (plugin API 0.3, part 10.3): the plugins' patterns of links on text — a task's key,
//! `TRACK-142` — matched in the editor (⌘ + hover underlines, ⌘-click), in commit messages (the
//! commit's details, the Git log), in Claude's chat and in Markdown (Claude's answers, the plugins'
//! windows, hover popups). A click goes back to the pattern's plugin as `link-activated`; a hover
//! asks it for a tooltip (`link-hovered` → `links.describe`, Markdown), which shows when it comes —
//! nothing after [`TOOLTIP_TIMEOUT`](crate::base::model::links::implementations::link_tooltips::TOOLTIP_TIMEOUT).
//!
//! The patterns live in a registry of the UI thread, each under the plugin hub of the window that
//! set it: the editor matches its own window's (its document's hub), and a click goes to the plugin
//! running in the window where it happened (each window runs its own). Text drawn without a
//! context — Markdown, a commit's message — matches every window's patterns, once. A plugin's
//! patterns go when it stops; a closed window's are skipped.

/// The enums, one per file.
mod enums {
    pub(super) mod target;
}
/// The structs, one per file.
mod structs {
    pub(super) mod link;
    pub(super) mod pattern;
    pub(super) mod registry;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod link_activation;
    pub(super) mod link_registry;
    pub(super) mod link_tooltips;
    pub(super) mod registry;
    pub(super) mod targets;
}

pub(crate) use enums::target::Target;
pub(crate) use implementations::link_activation::activate;
pub(crate) use implementations::link_registry::describe;
pub(crate) use implementations::link_registry::find;
pub(crate) use implementations::link_registry::forget;
pub(crate) use implementations::link_registry::set_patterns;
pub(crate) use implementations::link_tooltips::request_tooltip;
pub(crate) use implementations::targets::plugin_targets;
pub(crate) use implementations::targets::web_links;
pub(crate) use structs::link::Link;

use implementations::link_activation::target;
use implementations::link_registry::{REGISTRY, store_entity};
use implementations::registry::Answer;
#[cfg(test)]
use implementations::targets::targets;
use structs::pattern::Pattern;
use structs::registry::Registry;
