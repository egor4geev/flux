/// The titles a transcript carries; the last of each kind counts.
#[derive(Default)]
pub(in crate::services::transcript) struct Titles {
    pub(in crate::services::transcript) custom: Option<String>,
    pub(in crate::services::transcript) ai: Option<String>,
    pub(in crate::services::transcript) summary: Option<String>,
}
