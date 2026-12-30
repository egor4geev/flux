use flux_run::TestId;

use crate::run::api::TestReceiver;

/// A failed test on its way to a chat.
#[derive(Clone, Debug)]
pub(crate) struct TestMessage {
    /// The run it is from: the answer comes back there ([`RunPanel::sent`]).
    ///
    /// [`RunPanel::sent`]: crate::run::RunPanel::sent
    pub(crate) tab: u64,
    pub(crate) test: TestId,
    /// What failed and how, with the secrets taken out.
    pub(crate) snapshot: String,
    pub(crate) to: TestReceiver,
}
