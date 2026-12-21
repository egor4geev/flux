/// Updates of Flux (part 10.8, `crate::app::updates`).
#[derive(Debug, Clone, PartialEq)]
pub struct UpdateSettings {
    /// Look for a new version a few seconds after Flux starts and then once a day
    /// (`updates.check_automatically`).
    pub check_automatically: bool,
    /// Stable releases, or betas too (`updates.channel`); a beta build starts on Beta.
    pub channel: flux_update::Channel,
}
