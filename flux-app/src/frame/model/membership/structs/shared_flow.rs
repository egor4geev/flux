use gpui::Entity;

use crate::frame::model::membership::MembershipFlow;

/// The one [`MembershipFlow`] of the app, for Settings in every window.
pub(in crate::frame::model::membership) struct SharedFlow(
    pub(in crate::frame::model::membership) Entity<MembershipFlow>,
);
