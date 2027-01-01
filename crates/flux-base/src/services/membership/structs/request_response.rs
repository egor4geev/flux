#[derive(serde::Deserialize)]
pub(in crate::services::membership) struct RequestResponse {
    pub(in crate::services::membership) ok: bool,
    pub(in crate::services::membership) email_hint: Option<String>,
    pub(in crate::services::membership) expires_in_sec: u32,
}
