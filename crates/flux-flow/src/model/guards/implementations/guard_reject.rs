use crate::model::guards::GuardReject;

impl std::fmt::Display for GuardReject {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::SelfEcho => write!(f, "filtered own echo (anti-loop)"),
            Self::DuplicateEvent => write!(f, "duplicate event_id"),
            Self::TargetDenied(t) => write!(f, "target '{t}' is on deny list"),
            Self::TargetNotAllowed(t) => write!(f, "target '{t}' is not on allow list"),
            Self::CooldownActive { remaining_secs } => {
                write!(f, "cooldown active ({remaining_secs}s remaining)")
            }
            Self::MaxStreakReached { streak, limit } => {
                write!(f, "max consecutive streak reached ({streak}/{limit})")
            }
            Self::ConditionNotMet => write!(f, "guard condition did not match"),
        }
    }
}
