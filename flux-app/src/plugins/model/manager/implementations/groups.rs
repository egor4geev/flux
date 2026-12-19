use crate::i18n::tr;
use crate::plugins::PluginStatus;
use crate::plugins::model::manager::Shown;
use crate::plugins::model::store::PluginState;
use flux_plugin::registry::PluginSource;
use gpui::SharedString;

pub(in crate::plugins::model::manager) fn is_on(status: &PluginStatus) -> bool {
    matches!(
        status,
        PluginStatus::Running | PluginStatus::Starting | PluginStatus::Stopped { .. }
    )
}

pub(in crate::plugins) fn group_label(source: PluginSource) -> &'static str {
    match source {
        PluginSource::Dev => tr("Development"),
        PluginSource::Installed => tr("Downloaded"),
        PluginSource::Bundled => tr("Bundled"),
    }
}

/// The groups of the list, in its order: what the author works on first.
pub(in crate::plugins) const GROUPS: [PluginSource; 3] = [
    PluginSource::Dev,
    PluginSource::Installed,
    PluginSource::Bundled,
];

/// Builds and orders the manager rows on the window thread.
pub(in crate::plugins) fn shown(plugins: &[PluginState]) -> Vec<Shown> {
    let mut shown: Vec<Shown> = plugins
        .iter()
        .map(|plugin| Shown {
            id: plugin.id().to_string().into(),
            entry: plugin.entry.clone(),
            status: plugin.status.clone(),
            log: plugin.log.clone(),
        })
        .collect();
    shown.sort_by_key(|plugin| {
        GROUPS
            .iter()
            .position(|group| *group == plugin.entry.source)
            .unwrap_or(GROUPS.len())
    });
    shown
}

/// Filters the manager rows on the window thread.
pub(in crate::plugins) fn listed(shown: Vec<Shown>, query: String) -> Vec<Shown> {
    shown
        .into_iter()
        .filter(|plugin| plugin.matches(&query))
        .collect()
}

/// Finds the next selection in a nonempty list on the window thread.
pub(in crate::plugins) fn next_index(
    listed: &[Shown],
    selected: Option<&SharedString>,
    step: isize,
) -> usize {
    let current = selected.and_then(|id| listed.iter().position(|plugin| &plugin.id == id));
    match current {
        Some(index) => (index as isize + step).clamp(0, listed.len() as isize - 1) as usize,
        None => 0,
    }
}

/// Collects the development plugins to reload on the window thread.
pub(in crate::plugins) fn dev_ids(shown: Vec<Shown>) -> Vec<SharedString> {
    shown
        .into_iter()
        .filter(|plugin| plugin.entry.source == PluginSource::Dev && plugin.on())
        .map(|plugin| plugin.id)
        .collect()
}

/// Collects one group's rows on the window thread in list order.
pub(in crate::plugins) fn members(listed: &[Shown], group: PluginSource) -> Vec<&Shown> {
    listed
        .iter()
        .filter(|plugin| plugin.entry.source == group)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plugins::model::manager::{HELLO, candidate};
    use flux_plugin::install::CandidateKind;
    use flux_plugin::log::PluginLog;

    #[test]
    fn groups_keep_store_order_and_selection_stops_at_the_ends() {
        use PluginSource::{Bundled, Dev, Installed};
        let plugins =
            [("b", Bundled), ("z", Dev), ("a", Dev), ("i", Installed)].map(|(id, source)| {
                let mut entry = candidate(HELLO, CandidateKind::Archive).entry;
                entry.manifest.id = format!("test.{id}");
                entry.source = source;
                PluginState {
                    entry: entry.into(),
                    status: PluginStatus::Running,
                    log: PluginLog::memory(),
                }
            });
        let rows = listed(shown(&plugins), "  TEST. ".into());
        assert_eq!(
            rows.iter().map(|row| row.id.as_ref()).collect::<Vec<_>>(),
            ["test.z", "test.a", "test.i", "test.b"]
        );
        assert_eq!(members(&rows, Dev).len(), 2);
        assert_eq!(next_index(&rows, None, 1), 0);
        assert_eq!(next_index(&rows, Some(&rows[0].id), -1), 0);
        assert_eq!(next_index(&rows, Some(&rows[3].id), 1), 3);
        assert_eq!(
            dev_ids(rows),
            [SharedString::from("test.z"), SharedString::from("test.a")]
        );
    }
}
