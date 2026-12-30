use crate::membership::MemberRole;

#[derive(serde::Deserialize)]
pub(in crate::model::membership) struct Claims {
    // The version was checked before decoding v2. Reject a duplicate here.
    #[serde(rename = "v")]
    _version: u64,
    pub(in crate::model::membership) role: MemberRole,
    pub(in crate::model::membership) member_number: Option<u32>,
    pub(in crate::model::membership) status_bar_label: Option<String>,
    pub(in crate::model::membership) pro_price_rub: Option<u32>,
    pub(in crate::model::membership) pro_discount_after_pct: Option<u32>,
    pub(in crate::model::membership) email_hint: String,
    pub(in crate::model::membership) email_sha256: String,
    pub(in crate::model::membership) issued_at: String,
}
