use crate::model::membership::Certificate;

#[derive(serde::Deserialize)]
pub(in crate::services::membership) struct VerifyResponse {
    pub(in crate::services::membership) ok: bool,
    #[serde(flatten)]
    pub(in crate::services::membership) certificate: Certificate,
}
