use std::time::Instant;

use flux_base::membership::MembershipError;

use crate::frame::model::membership::{Operation, SentCode};

/// Where the person is on the way to their status. One for the whole app: Settings may close and open
/// again, in another window too, while the server answers.
///
/// No `Debug`: the address and the access code are in no log.
#[derive(Default)]
pub(in crate::frame::model::membership) struct Activation {
    /// The address as it was typed, kept only while Flux runs.
    pub(in crate::frame::model::membership) email: String,
    pub(in crate::frame::model::membership) access_code: Option<String>,
    /// The code waits to be typed.
    pub(in crate::frame::model::membership) sent: Option<SentCode>,
    pub(in crate::frame::model::membership) busy: Option<Operation>,
    /// What the last operation ended with.
    pub(in crate::frame::model::membership) failed: Option<(Operation, MembershipError)>,
    /// A status there is, and the person confirms the email again to refresh it.
    pub(in crate::frame::model::membership) renewing: bool,
    /// When the last email went out, for the server's pause between two.
    pub(in crate::frame::model::membership) last_sent: Option<Instant>,
    /// The server asked to wait: no new email until then.
    pub(in crate::frame::model::membership) wait_until: Option<Instant>,
}
