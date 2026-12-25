use crate::api::bindings::Plugin;

/// The exports of a plugin's component, by the API version it was built for.
pub(in crate::services::runtime) enum Exports {
    Current(Plugin),
    /// Built for 0.2: called through its bindings, with the values converted
    /// ([`crate::compat`]).
    V0_2(crate::compat::bindings::Plugin),
    /// Built for 0.3 or 0.4 ([`crate::compat::v03`]).
    V0_3(crate::compat::v03::bindings::Plugin),
    /// Built for 0.5 ([`crate::compat::v05`]).
    V0_5(crate::compat::v05::bindings::Plugin),
    /// Built for 0.6 ([`crate::compat::v06`]).
    V0_6(crate::compat::v06::bindings::Plugin),
    /// Built for 0.7 ([`crate::compat::v07`]).
    V0_7(crate::compat::v07::bindings::Plugin),
    /// Built for 0.8 ([`crate::compat::v08`]).
    V0_8(crate::compat::v08::bindings::Plugin),
    /// Built for 0.9 ([`crate::compat::v09`]).
    V0_9(crate::compat::v09::bindings::Plugin),
    V0_10(crate::compat::v010::bindings::Plugin),
    /// Built for 0.11 ([`crate::compat::v011`]).
    V0_11(crate::compat::v011::bindings::Plugin),
}
