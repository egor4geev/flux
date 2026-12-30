use std::path::PathBuf;

#[derive(Clone)]
pub(in crate::services::membership) struct Client {
    pub(in crate::services::membership) path: Option<PathBuf>,
    #[cfg(test)]
    pub(in crate::services::membership) server: Option<String>,
    #[cfg(test)]
    pub(in crate::services::membership) test_key: Option<[u8; 32]>,
    #[cfg(feature = "scenario")]
    pub(in crate::services::membership) role: Option<crate::membership::MemberRole>,
    #[cfg(feature = "scenario")]
    pub(in crate::services::membership) api: Option<String>,
}
