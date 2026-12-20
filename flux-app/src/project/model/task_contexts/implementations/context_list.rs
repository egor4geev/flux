use std::collections::HashMap;

use flux_search::{FuzzyMatch, match_list};

use crate::i18n::trn;
use crate::project::model::task_contexts::Saved;

/// Matches context titles against the picker query on the UI thread.
pub(in crate::project) fn refilter(contexts: &[Saved], query: &str) -> Vec<FuzzyMatch> {
    let titles: Vec<&str> = contexts.iter().map(|saved| saved.title.as_str()).collect();
    match_list(query, &titles)
}

/// Resolves a picker match to its original context on the UI thread.
pub(in crate::project) fn context<'a>(
    contexts: &'a [Saved],
    matches: &[FuzzyMatch],
    index: usize,
) -> Option<&'a Saved> {
    contexts.get(matches.get(index)?.index)
}

/// What a row says under its title: how many tabs, whose, when.
/// Formatted on the UI thread when the picker draws the row.
pub(in crate::project) fn detail(
    saved: &Saved,
    names: &HashMap<String, String>,
    now: i64,
) -> String {
    let tabs = saved.tabs.files.len() + saved.tabs.chats.len();
    let mut parts = vec![trn(tabs, "{n} tab", "{n} tabs")];
    if let Some(plugin) = &saved.plugin {
        parts.push(names.get(plugin).cloned().unwrap_or_else(|| plugin.clone()));
    }
    parts.push(crate::git::log::format_time(now, saved.saved_at as i64));
    parts.join(" · ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::model::task_contexts::saved;

    #[test]
    fn filtered_rows_refer_to_the_original_contexts() {
        let contexts = [saved("user:Build", 2), saved("user:Release", 1)];
        let matches = refilter(&contexts, "rel");
        assert_eq!(context(&contexts, &matches, 0), Some(&contexts[1]));
        assert_eq!(context(&contexts, &matches, 1), None);
    }

    #[test]
    fn details_count_files_and_chats_and_fall_back_to_the_plugin_id() {
        let entry = saved("plugin:flux.yandex:TRACK-1", 1_760_000_000);
        let now = entry.saved_at as i64;
        let mut names = HashMap::new();
        let tabs = trn(2, "{n} tab", "{n} tabs");
        assert!(detail(&entry, &names, now).starts_with(&format!("{tabs} · flux.yandex · ")));
        names.insert("flux.yandex".into(), "Tracker".into());
        assert!(detail(&entry, &names, now).starts_with(&format!("{tabs} · Tracker · ")));
    }
}
