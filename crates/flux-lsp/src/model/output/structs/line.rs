use std::time::Duration;

use crate::model::output::LogSource;

pub(in crate::model::output) struct Line {
    pub(in crate::model::output) at: Duration,
    pub(in crate::model::output) source: LogSource,
    pub(in crate::model::output) text: String,
}
