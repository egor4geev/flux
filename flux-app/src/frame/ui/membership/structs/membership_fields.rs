use gpui::{Entity, Subscription};

use crate::base::input::TextInput;

/// What is being typed in [`MembershipCard`](super::membership_card::MembershipCard). Each screen
/// comes with fields of its own: neither they nor their ⌘Z keep the address of the one before.
pub(in crate::frame::ui::membership) struct MembershipFields {
    pub(in crate::frame::ui::membership) email: Entity<TextInput>,
    pub(in crate::frame::ui::membership) access_code: Entity<TextInput>,
    pub(in crate::frame::ui::membership) code: Entity<TextInput>,
    pub(in crate::frame::ui::membership) _subscriptions: [Subscription; 3],
}
