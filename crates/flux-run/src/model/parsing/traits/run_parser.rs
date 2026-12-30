use std::time::Instant;

use crate::api::TestEvent;

/// Reads the output of a runner: every line once, in order.
pub(crate) trait RunParser: Send {
    /// A line without its end, as it came at `now`.
    fn line(&mut self, line: &str, now: Instant, events: &mut Vec<TestEvent>);

    /// The output is over. `report` is what the runner wrote to its report file.
    fn end(&mut self, report: Option<&str>, events: &mut Vec<TestEvent>);
}
