use crate::event::PauseReason;

pub(in crate::model::engine) enum PauseCheck {
    Ready,
    StillPaused {
        new_retry_after: Option<u64>,
        new_reason: Option<PauseReason>,
    },
}
