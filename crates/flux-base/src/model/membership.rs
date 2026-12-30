//! Input rules and verification of the signed v2 certificate.
mod structs {
    pub(super) mod certificate;
    pub(super) mod claims;
}
mod implementations {
    pub(super) mod certificate;
    #[cfg(test)]
    pub(crate) mod fixtures;
    pub(crate) mod input;
    mod membership;
}

#[cfg(test)]
pub(crate) use implementations::fixtures;
pub(crate) use implementations::{certificate::PUBLIC_KEY, input};
pub(crate) use structs::certificate::Certificate;
use structs::claims::Claims;
