use std::sync::Arc;

use flux_plugin::registry::PluginEntry;
use gpui::App;

use crate::base::settings;
use crate::plugins::api::PluginStatus;
use crate::plugins::model::store::{Follow, PluginsChanged};

pub(in crate::plugins::model::store) fn changes_generation(cx: &App) -> u64 {
    cx.try_global::<PluginsChanged>()
        .map_or(0, |changes| changes.generation)
}

/// The plugins changed without a window's store (the welcome guide installed one, perhaps before
/// any window opened): every window's store finds them again, and their languages, themes and
/// icons are in place at once — a theme just installed can be chosen right away.
pub fn changed_everywhere(cx: &mut App) {
    cx.default_global::<PluginsChanged>().generation += 1;
    let dev = settings::dev_plugins(cx);
    let scan = flux_plugin::registry::scan(crate::plugins::bundled::plugins(), &dev);
    let turned_on: Vec<Arc<PluginEntry>> = scan
        .plugins
        .into_iter()
        .filter(|entry| entry.problem.is_none() && settings::plugin_enabled(entry.id(), cx))
        .map(Arc::new)
        .collect();
    for (id, problem) in crate::base::contributions::refresh(&turned_on, cx) {
        log::warn!("plugin {id}: {problem}");
    }
}

/// [`Follow`] for a plugin in `status`, on or off in the settings now, able to run (no problem),
/// and `replaced` by a new version.
pub(in crate::plugins::model::store) fn follow(
    status: &PluginStatus,
    enabled: bool,
    runnable: bool,
    replaced: bool,
) -> Follow {
    match status {
        PluginStatus::Unavailable(_) => Follow::Keep,
        PluginStatus::Disabled if enabled && runnable => Follow::Start,
        PluginStatus::Disabled => Follow::Keep,
        _ if !enabled => Follow::TurnOff,
        _ if replaced && runnable => Follow::Start,
        _ => Follow::Keep,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::SharedString;

    /// A window follows what another window or the welcome guide did to the plugins (part 10.7).
    #[test]
    fn a_store_follows_changes_made_elsewhere() {
        let stopped = PluginStatus::Stopped {
            error: "trap".into(),
            details: SharedString::default(),
        };
        // Turned on elsewhere: it starts here too; turned off: it stops.
        assert_eq!(
            follow(&PluginStatus::Disabled, true, true, false),
            Follow::Start
        );
        assert_eq!(
            follow(&PluginStatus::Running, false, true, false),
            Follow::TurnOff
        );
        assert_eq!(follow(&stopped, false, true, false), Follow::TurnOff);
        // A new version replaces the running one; a plugin that stopped by itself stays stopped.
        assert_eq!(
            follow(&PluginStatus::Running, true, true, true),
            Follow::Start
        );
        assert_eq!(
            follow(&PluginStatus::Running, true, true, false),
            Follow::Keep
        );
        assert_eq!(follow(&stopped, true, true, false), Follow::Keep);
        // A plugin that can't run doesn't start, whatever the settings say.
        assert_eq!(
            follow(&PluginStatus::Disabled, true, false, false),
            Follow::Keep
        );
        assert_eq!(
            follow(&PluginStatus::Unavailable("api".into()), true, false, true),
            Follow::Keep
        );
        assert_eq!(
            follow(&PluginStatus::Disabled, false, true, true),
            Follow::Keep
        );
    }
}
