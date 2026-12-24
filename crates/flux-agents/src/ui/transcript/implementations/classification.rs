use crate::model::transcript::{FoldKey, Item, leads_turn, top_gap};
use crate::ui::transcript::{TranscriptState, hash_entry};
use flux_agent::Entry;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

/// What an item looks like, cheaply: when it changes, the list measures the item again.
pub(in crate::ui::transcript) fn item_fingerprint(
    entries: &[Entry],
    items: &[Item],
    index: usize,
    working: bool,
    state: &TranscriptState,
) -> u64 {
    let mut hasher = DefaultHasher::new();
    leads_turn(entries, items, index).hash(&mut hasher);
    top_gap(entries, items, index).to_bits().hash(&mut hasher);
    // Marks don't change a height; the entry of the current match is open and whole.
    let held = &entries[items[index].range()];
    let current = state.search_current();
    current
        .filter(|id| held.iter().any(|entry| entry.id == *id))
        .hash(&mut hasher);
    match items[index] {
        Item::Entry(entry) => hash_entry(&entries[entry], state, &mut hasher),
        Item::Group { start, end } => {
            7u8.hash(&mut hasher);
            (working && index + 1 == items.len()).hash(&mut hasher);
            for entry in &entries[start..end] {
                state
                    .opened
                    .get(&FoldKey::Group(entry.id))
                    .hash(&mut hasher);
                state.opened.get(&FoldKey::Row(entry.id)).hash(&mut hasher);
                hash_entry(entry, state, &mut hasher);
            }
        }
    }
    hasher.finish()
}
