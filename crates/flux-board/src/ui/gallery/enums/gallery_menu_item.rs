use flux_base::icons::IconName;
use gpui::SharedString;

use crate::ui::gallery::enums::gallery_menu_action::GalleryMenuAction;

/// One row inside a gallery filter or action dropdown menu.
#[derive(Clone, Debug)]
pub(in crate::ui::gallery) enum GalleryMenuItem {
    Caption(SharedString),
    Separator,
    Entry {
        label: SharedString,
        checked: bool,
        icon: Option<IconName>,
        agent_id: Option<String>,
        danger: bool,
        action: GalleryMenuAction,
    },
}
