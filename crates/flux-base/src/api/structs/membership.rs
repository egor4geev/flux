use crate::membership::MemberRole;

/// Only values from the verified certificate are used. The UI localizes the role.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Membership {
    pub role: MemberRole,
    pub member_number: Option<u32>,
    pub in_status_bar: bool,
    pub pro_price_rub: Option<u32>,
    pub pro_discount_after_pct: Option<u32>,
    pub email_hint: String,
    pub issued_at: String,
}
