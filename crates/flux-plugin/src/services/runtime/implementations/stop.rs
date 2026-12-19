use crate::services::runtime::Stop;

impl Stop {
    pub(in crate::services::runtime) fn new(
        error: impl Into<String>,
        details: impl Into<String>,
    ) -> Self {
        Stop {
            error: error.into(),
            details: details.into(),
        }
    }
}
