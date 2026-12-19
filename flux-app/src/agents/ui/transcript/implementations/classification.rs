use crate::agents::model::transcript::{Item, leads_turn, top_gap};
use crate::agents::ui::transcript::{TranscriptState, hash_entry};
use flux_agent::Entry;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

/// What an item looks like, cheaply: when it changes, the list measures the item again.
pub(in crate::agents::ui::transcript) fn item_fingerprint(
    entries: &[Entry],
    items: &[Item],
    index: usize,
    working: bool,
    state: &TranscriptState,
) -> u64 {
    let mut hasher = DefaultHasher::new();
    leads_turn(entries, items, index).hash(&mut hasher);
    top_gap(entries, items, index).to_bits().hash(&mut hasher);
    if let Some(search) = &state.search {
        (&search.needle, search.current).hash(&mut hasher);
    }
    match items[index] {
        Item::Entry(entry) => hash_entry(&entries[entry], state, &mut hasher),
        Item::Group { start, end } => {
            7u8.hash(&mut hasher);
            (working && index + 1 == items.len()).hash(&mut hasher);
            state.opened.get(&entries[start].id).hash(&mut hasher);
            for entry in &entries[start..end] {
                hash_entry(entry, state, &mut hasher);
            }
        }
    }
    hasher.finish()
}
