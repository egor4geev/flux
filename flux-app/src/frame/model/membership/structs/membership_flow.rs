use gpui::Task;

use crate::frame::model::membership::Activation;

/// [`Activation`] with its operations under way: they go on while Settings are closed.
pub(in crate::frame) struct MembershipFlow {
    pub(in crate::frame::model::membership) activation: Activation,
    pub(in crate::frame::model::membership) _operation: Task<()>,
    /// Redraws the countdown and the end of the code's time.
    pub(in crate::frame::model::membership) _clock: Task<()>,
}
