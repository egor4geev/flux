//! Building the items: switches, separators.

use crate::base::ui::context_menu::Item;

/// Whether the items have a switch: then every entry leaves room for a check mark, so the labels
/// line up (as macOS menus do).
pub(in crate::base::ui::context_menu) fn has_switches(items: &[Item]) -> bool {
    items.iter().any(|item| {
        matches!(
            item,
            Item::Entry {
                checked: Some(_),
                ..
            }
        )
    })
}

pub(in crate::base::ui::context_menu) fn push_separator(items: &mut Vec<Item>) {
    if !items.is_empty() && !matches!(items.last(), Some(Item::Separator)) {
        items.push(Item::Separator);
    }
}
