//! `secrets`: the plugin's secrets, which Flux keeps encrypted ([`crate::secrets`]) under the
//! plugin's service ([`store::service`]), apart from its files. [`crate::install::uninstall`]
//! removes them with the plugin. Waiting for them (another Flux writing them) doesn't count toward
//! the plugin's time limit.

/// The code, by purpose: the WIT interfaces answered for the plugin's `State`, `HostState`'s
/// methods (named as its file), the functions.
mod implementations {
    pub(super) mod secrets_host;
}
