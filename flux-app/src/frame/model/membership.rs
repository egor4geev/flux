//! Confirming one's status in Flux by a code from an email: where the person is on the way, what is on
//! its way to the server, and what the interface says of it. The status itself, its file and the network
//! are [`flux_base::membership`]'s.

mod enums {
    pub(super) mod operation;
    pub(super) mod screen;
}
mod structs {
    pub(super) mod activation;
    pub(super) mod membership_flow;
    pub(super) mod sent_code;
    pub(super) mod shared_flow;
}
mod implementations {
    mod activation;
    mod membership_flow;
    pub(super) mod words;
}

pub(in crate::frame) use enums::operation::Operation;
pub(in crate::frame) use enums::screen::Screen;
pub(crate) use implementations::words::role_name;
pub(in crate::frame) use implementations::words::{
    confirmed_on, countdown, explain, masked, price_line,
};
use structs::activation::Activation;
pub(in crate::frame) use structs::membership_flow::MembershipFlow;
use structs::sent_code::SentCode;
use structs::shared_flow::SharedFlow;
