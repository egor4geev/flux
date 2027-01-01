/// The only two fields retained from a successful verification response.
#[derive(serde::Deserialize, serde::Serialize)]
pub(crate) struct Certificate {
    pub(in crate::model::membership) payload_canonical: String,
    pub(in crate::model::membership) signature_b64: String,
}
