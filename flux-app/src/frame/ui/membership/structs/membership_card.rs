use gpui::{Entity, FocusHandle, Subscription};

use crate::frame::model::membership::{MembershipFlow, Operation, Screen};
use crate::frame::ui::membership::MembershipFields;

/// The block of a Settings window. What it shows is in [`MembershipFlow`], the app's own: the fields
/// here are only what is being typed.
pub(in crate::frame) struct MembershipCard {
    pub(in crate::frame::ui::membership) flow: Entity<MembershipFlow>,
    pub(in crate::frame::ui::membership) fields: MembershipFields,
    /// The field for a friend's access code is unfolded.
    pub(in crate::frame::ui::membership) with_access_code: bool,
    /// As of the last change of the flow: the focus moves when the screen does.
    pub(in crate::frame::ui::membership) screen: Screen,
    pub(in crate::frame::ui::membership) busy: Option<Operation>,
    pub(in crate::frame::ui::membership) focus_handle: FocusHandle,
    pub(in crate::frame::ui::membership) _subscriptions: Vec<Subscription>,
}
