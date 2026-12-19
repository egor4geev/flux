//! The notification center of a window — the Notifications tool window of JetBrains IDEs. Every
//! event worth telling (a git operation's result, an error with git's output, a language server
//! installed, a file changed on disk) is one [`Notification`](crate::base::notifications::Notification) sent to [`NotificationCenter::notify`]:
//! it goes to the journal (the Notifications window on the right) and, as its group's display
//! setting says, to a card in the corner. The journal lives as long as the window (not kept between
//! launches, as in JetBrains).
//!
//! A source is a [`NotificationGroup`]; a plugin (stage 8) is one more source,
//! `NotificationGroup::Plugin(id)`: it registers its group ([`register_group`]) with a title and a
//! default display, which then shows in Settings → Notifications; it can update its notifications
//! by id (a task's [`Progress`](crate::base::notifications::Progress)), expire and remove them. Its actions are gpui actions (the plugin's
//! commands); questions go through [`crate::base::dialog`].
//!
//! Display (as in JetBrains): per group, a card that goes away by itself, a sticky card, the
//! journal only, or nothing; Do Not Disturb turns the cards off. Whether and how long a card shows
//! is [`card_life`].

/// The enums, one per file.
mod enums {
    pub(super) mod display;
    pub(super) mod notification_group;
}
/// The structs, one per file.
mod structs {
    pub(super) mod entry;
    pub(super) mod notification_center;
    pub(super) mod plugin_groups;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod display;
    pub(super) mod notification_center;
    pub(super) mod notification_group;
    pub(super) mod plugin_groups;
    pub(super) mod unread_counts;
}

pub use enums::display::Display;
pub use enums::notification_group::NotificationGroup;
pub use implementations::notification_center::NotificationId;
pub use implementations::plugin_groups::card_life;
pub use implementations::plugin_groups::display_of;
pub use implementations::plugin_groups::groups;
pub use implementations::plugin_groups::register_group;
pub use implementations::unread_counts::unread;
pub use implementations::unread_counts::unread_kind;
pub use structs::entry::Entry;
pub use structs::notification_center::NotificationCenter;

use structs::plugin_groups::PluginGroups;

pub(crate) use crate::base::api::{GroupInfo, NotificationCenterEvent};
