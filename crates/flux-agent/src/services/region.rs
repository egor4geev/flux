//! Public IP country detection keyed by outbound network route.
//!
//! Multiple agents sharing the same route (e.g., system proxy or direct) share a single network
//! check; an agent configured with its own proxy checks its own route independently.

/// The enums, one per file.
mod enums {
    pub(super) mod route_key;
}
/// The structs, one per file.
mod structs {
    pub(super) mod location;
    pub(super) mod service;
}
/// The code: the methods of the type above (named as its file), the network check and the parsing
/// of country codes.
mod implementations {
    pub(super) mod country_codes;
    pub(super) mod country_lookup;
    mod route_key;
}

pub use enums::route_key::RouteKey;
pub use implementations::country_codes::{
    flag, invalid_codes, normalize, parse_codes, parse_country_is, parse_trace,
};
pub use implementations::country_lookup::{detect, system_proxy};
pub use structs::location::Location;
use structs::service::Service;
