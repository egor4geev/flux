//! Releasing the trees of tabs not looked at for a while, all but the recent ones.

use std::time::{Duration, Instant};

use gpui::{App, Context, Entity};

use crate::editor::Editor;
use crate::editor::model::highlighter::structs::editors_provider::EditorsProviderFn;
use crate::editor::model::highlighter::{EditorsProvider, KeptLines, TreeSweep};

/// A tab out of sight this long lets its tree go (unless it is among the [`KEEP_RECENT`] drawn
/// last); it is parsed again when shown.
pub const RELEASE_AFTER: Duration = Duration::from_secs(10 * 60);

/// This many tabs drawn last keep their trees, however long ago they were on screen.
pub const KEEP_RECENT: usize = 10;

/// The colors kept for this many lines above and below the ones last on screen, when the tree goes.
const KEPT_MARGIN: usize = 100;

/// Lets the tree of a tab long out of sight go, keeping the colors of the lines around those last
/// on screen. Not while a parse runs (the tab was just shown or edited).
fn release_tree(editor: &mut Editor, _cx: &mut Context<Editor>) {
    let text = editor.document.text();
    let highlighter = &mut editor.highlighter;
    let Some(syntax) = &mut highlighter.syntax else {
        return;
    };
    if syntax.tree().is_none() || syntax.is_parsing() {
        return;
    }
    let (shown_first, shown_end) = highlighter.last_lines.get();
    let first = shown_first.saturating_sub(KEPT_MARGIN);
    let end = (shown_end + KEPT_MARGIN).min(text.len_lines());
    let spans = if highlighter.maps.is_empty() {
        Vec::new()
    } else {
        syntax.highlight_lines(text, first..end, &highlighter.maps)
    };
    highlighter.kept = Some(KeptLines { first, spans });
    syntax.release();
    highlighter.parse_task = None;
    highlighter.wanted = false;
}

/// How long a tab may stay out of sight with its tree: [`RELEASE_AFTER`]; scenarios may shorten it
/// (`FLUX_SCENARIO_TREE_RELEASE`, seconds).
fn release_after() -> Duration {
    #[cfg(feature = "scenario")]
    if let Some(secs) = std::env::var("FLUX_SCENARIO_TREE_RELEASE")
        .ok()
        .and_then(|value| value.parse::<u64>().ok())
    {
        return Duration::from_secs(secs);
    }
    RELEASE_AFTER
}

/// Registers the window callback that lists all open editors for the parse-tree sweep.
pub fn set_editors_provider(provider: EditorsProviderFn, cx: &mut App) {
    cx.set_global(EditorsProvider(provider));
}

/// Starts the sweep once, with the first tab drawn: every tenth of [`release_after`] it looks at
/// the open tabs ([`sweep`]).
pub(in crate::editor::model::highlighter) fn ensure_sweep(cx: &mut App) {
    if cx.has_global::<TreeSweep>() {
        return;
    }
    let every = release_after() / 10;
    let task = cx.spawn(async move |cx| {
        loop {
            cx.background_executor().timer(every).await;
            if cx.update(sweep).is_err() {
                break;
            }
        }
    });
    cx.set_global(TreeSweep { _task: task });
}

/// The trees of the tabs out of sight for [`release_after`] go, except for the [`KEEP_RECENT`]
/// drawn last. A tab counts as on screen while a window drew it in its last frame.
pub(in crate::editor::model::highlighter) fn sweep(cx: &mut App) {
    let Some(provider) = cx.try_global::<EditorsProvider>().map(|p| p.0) else {
        return;
    };
    let now = Instant::now();
    let mut tabs: Vec<(Entity<Editor>, Instant)> = Vec::new();
    for editor in provider(cx) {
        let seen = if cx.entity_drawn(editor.entity_id()) {
            Some(now)
        } else {
            editor.read(cx).highlighter.last_drawn
        };
        if let Some(seen) = seen {
            tabs.push((editor, seen));
        }
    }
    let release_after = release_after();
    for (editor, _) in release_list(tabs, now, release_after) {
        editor.update(cx, release_tree);
    }
}

/// The tabs whose trees go: out of sight for `release_after` and not among the [`KEEP_RECENT`]
/// drawn last.
fn release_list<T>(
    mut tabs: Vec<(T, Instant)>,
    now: Instant,
    release_after: Duration,
) -> Vec<(T, Instant)> {
    tabs.sort_by_key(|(_, seen)| std::cmp::Reverse(*seen));
    tabs.into_iter()
        .skip(KEEP_RECENT)
        .filter(|(_, seen)| now.saturating_duration_since(*seen) >= release_after)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Out of sight long enough and not among the ones drawn last: their trees go.
    #[test]
    fn trees_go_from_old_tabs_beyond_the_recent_ones() {
        let now = Instant::now();
        let ago = |minutes: u64| now - Duration::from_secs(minutes * 60);
        // 12 tabs: two drawn just now, ten drawn 11–20 minutes ago.
        let mut tabs: Vec<(usize, Instant)> = vec![(100, now), (101, ago(1))];
        tabs.extend((0..10).map(|tab| (tab, ago(11 + tab as u64))));
        let released: Vec<usize> = release_list(tabs, now, RELEASE_AFTER)
            .into_iter()
            .map(|(tab, _)| tab)
            .collect();
        // The ten drawn last keep theirs (100, 101 and 0..=7); 8 and 9 are older.
        assert_eq!(released, [8, 9]);

        // Recent enough: kept even beyond the ten.
        let tabs: Vec<(usize, Instant)> = (0..15).map(|tab| (tab, ago(2))).collect();
        assert!(release_list(tabs, now, RELEASE_AFTER).is_empty());
    }
}
