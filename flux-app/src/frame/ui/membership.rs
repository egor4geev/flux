//! «Status in Flux» on Settings → System: the email, the code from it, the status with its card.

mod structs {
    pub(super) mod membership_card;
    pub(super) mod membership_fields;
}
mod implementations {
    mod membership_card;
    mod membership_card_render;
    mod membership_fields;
    pub(super) mod role_sign;
}

pub(in crate::frame) use implementations::role_sign::extra;
pub(crate) use implementations::role_sign::{PLACE, role_sign};
pub(in crate::frame) use structs::membership_card::MembershipCard;
use structs::membership_fields::MembershipFields;
