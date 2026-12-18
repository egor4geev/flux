//! Notifications: cards in the bottom right corner of the window, above the status bar — the
//! balloons of JetBrains IDEs. An operation's result ("Checked out feature/x"), with actions as
//! links ("Restore", "Resolve…", "Details"): an action is a gpui action dispatched on the window,
//! so whoever handles it (the workspace, mostly) needs no reference to the card.
//!
//! The cards show what the window's [`NotificationCenter`](crate::base::notification_center) decides:
//! every card is a journal entry with the same id. How long a card stays is its [`CardLife`] — a
//! few seconds (longer with actions), or until closed (errors, a task in progress, sticky groups).
//! At most [`MAX_SHOWN`](crate::base::ui::notifications::implementations::notifications::MAX_SHOWN) are shown: a new card pushes the oldest out. Closing a card with × or
//! running one of its actions tells the center ([`CardEvent`]): the entry becomes read; a card that
//! times out leaves it unread.
//!
//! Motion: a card slides in from the right with a bounce ([`motion::BOUNCE`](crate::base::motion::BOUNCE)); one that goes slides
//! out to the right and fades, drawn without input until its exit ends ([`motion::Leaving`](crate::base::motion::Leaving) — the
//! cards keep it meanwhile); the rest of the stack glides to its new place ([`Glide`]). A card
//! changed in place fades its new icon and text in ([`motion::FADE`](crate::base::motion::FADE); a success's check bounces),
//! the done part of its bar glides to the new fraction ([`motion::SMOOTH`](crate::base::motion::SMOOTH)); an unknown amount of
//! work sweeps across the bar while it goes on. The close button fades in under the pointer.

/// The enums, one per file.
mod enums {
    pub(super) mod card_event;
    pub(super) mod card_life;
    pub(super) mod notification_kind;
    pub(super) mod progress;
    pub(super) mod slot;
}
/// The structs, one per file.
mod structs {
    pub(super) mod glide;
    pub(super) mod glide_state;
    pub(super) mod notification;
    pub(super) mod notifications;
    pub(super) mod shown;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod card_metrics;
    pub(super) mod card_parts;
    pub(super) mod glide;
    pub(super) mod glide_state;
    pub(super) mod notification;
    pub(super) mod notifications;
    pub(super) mod overlay;
    pub(super) mod shown;
    pub(super) mod slot;
}

pub use enums::card_event::CardEvent;
pub use enums::card_life::CardLife;
pub use enums::notification_kind::NotificationKind;
pub use enums::progress::Progress;
pub use implementations::card_metrics::LONG;
pub use implementations::card_metrics::SHORT;
pub use implementations::card_metrics::WIDTH;
pub use implementations::card_parts::kind_icon;
pub use implementations::card_parts::progress_bar;
pub use implementations::overlay::overlay;
pub use structs::notification::Notification;
pub use structs::notifications::Notifications;

use enums::slot::Slot;
use implementations::card_parts::bar;
use structs::glide::Glide;
use structs::glide_state::GlideState;
use structs::shown::Shown;
