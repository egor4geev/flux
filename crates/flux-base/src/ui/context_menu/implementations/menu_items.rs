//! Building the items: icons, switches, separators.

use crate::icons::IconName;
use crate::ui::context_menu::Item;

/// Whether some of the items have a switch or an icon: then every one leaves room for it, so the labels line up (as macOS
/// menus do).
pub(in crate::ui::context_menu) fn has_marks(items: &[Item]) -> bool {
    items.iter().any(|item| match item {
        Item::Entry { checked, icon, .. } => checked.is_some() || icon.is_some(),
        Item::Submenu { icon, .. } => icon.is_some(),
        Item::Separator => false,
    })
}

/// The icon of the entry added last.
pub(in crate::ui::context_menu) fn set_icon(items: &mut [Item], name: IconName) {
    if let Some(Item::Entry { icon, .. }) = items.last_mut() {
        *icon = Some((name, None));
    }
}

/// The entry added last is a destructive one.
pub(in crate::ui::context_menu) fn set_danger(items: &mut [Item]) {
    if let Some(Item::Entry { danger, .. }) = items.last_mut() {
        *danger = true;
    }
}

pub(in crate::ui::context_menu) fn push_separator(items: &mut Vec<Item>) {
    if !items.is_empty() && !matches!(items.last(), Some(Item::Separator)) {
        items.push(Item::Separator);
    }
}
