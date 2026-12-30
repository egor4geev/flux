use crate::api::BreakpointDetails;

impl BreakpointDetails {
    /// Without the fields nothing was written in.
    pub(crate) fn tidy(self) -> Self {
        let written = |text: Option<String>| {
            text.map(|text| text.trim().to_string())
                .filter(|text| !text.is_empty())
        };
        Self {
            condition: written(self.condition),
            hits: written(self.hits),
            message: written(self.message),
        }
    }
}
