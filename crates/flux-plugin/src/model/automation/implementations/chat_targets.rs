//! The targets plugins offer for automations (chats), and who listens to their changes.

use std::sync::atomic::Ordering;
use std::sync::{Mutex, OnceLock};

use crate::api::AutomationTarget;
use crate::model::automation::{NEXT_WATCHER, OfferedTargets, TargetRegistry};

/// Maximum character length for `label` and `origin_target` on emitted triggers.
pub const MAX_LABEL_CHARS: usize = 200;

/// The most targets a plugin offers to the pickers (`set-targets`); the rest are dropped.
pub const MAX_TARGETS: usize = 2000;

/// Maximum characters of a target's title and detail (longer ones are cut).
pub const MAX_TARGET_TITLE_CHARS: usize = 200;

pub(in crate::model::automation) fn target_registry() -> &'static Mutex<TargetRegistry> {
    static REG: OnceLock<Mutex<TargetRegistry>> = OnceLock::new();
    REG.get_or_init(|| Mutex::new(TargetRegistry::default()))
}

pub(in crate::model::automation) fn notify_targets(reg: &mut TargetRegistry, plugin: &str) {
    reg.subscribers
        .retain(|tx| tx.unbounded_send(plugin.to_string()).is_ok());
}

/// Replaces `plugin`'s targets (deduplicated by id, capped at [`MAX_TARGETS`], titles cut at
/// [`MAX_TARGET_TITLE_CHARS`]; an empty or over-long id is dropped, never cut) and tells the
/// subscribers. `guard` is the calling instance's slot: reused, or made on the first call.
pub(crate) fn set_targets(
    plugin: &str,
    targets: Vec<AutomationTarget>,
    guard: &mut Option<OfferedTargets>,
) {
    let mut seen = std::collections::HashSet::new();
    let clean: Vec<AutomationTarget> = targets
        .into_iter()
        .filter(|t| {
            let id = t.id.trim();
            !id.is_empty() && id.chars().count() <= MAX_LABEL_CHARS && seen.insert(id.to_string())
        })
        .take(MAX_TARGETS)
        .map(|t| AutomationTarget {
            id: t.id.trim().to_string(),
            title: cut_chars(&t.title, MAX_TARGET_TITLE_CHARS),
            detail: t
                .detail
                .map(|d| cut_chars(&d, MAX_TARGET_TITLE_CHARS))
                .filter(|d| !d.is_empty()),
            open: t.open,
            private: t.private,
        })
        .collect();
    let id = guard
        .get_or_insert_with(|| OfferedTargets {
            id: NEXT_WATCHER.fetch_add(1, Ordering::Relaxed),
            plugin: plugin.to_string(),
        })
        .id;
    let mut reg = target_registry().lock().unwrap_or_else(|p| p.into_inner());
    let changed = reg
        .by_plugin
        .get(plugin)
        .is_none_or(|(_, old)| *old != clean);
    reg.by_plugin.insert(plugin.to_string(), (id, clean));
    if changed {
        notify_targets(&mut reg, plugin);
    }
}

fn cut_chars(text: &str, max_chars: usize) -> String {
    text.trim().chars().take(max_chars).collect()
}

/// The targets `plugin` offers to the pickers right now (empty when it offers none or stopped).
pub fn targets_for(plugin: &str) -> Vec<AutomationTarget> {
    target_registry()
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .by_plugin
        .get(plugin)
        .map(|(_, targets)| targets.clone())
        .unwrap_or_default()
}

/// A stream of plugin ids whose offered targets changed (set, or gone with the instance).
pub fn subscribe_targets() -> futures::channel::mpsc::UnboundedReceiver<String> {
    let (tx, rx) = futures::channel::mpsc::unbounded();
    target_registry()
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .subscribers
        .push(tx);
    rx
}
