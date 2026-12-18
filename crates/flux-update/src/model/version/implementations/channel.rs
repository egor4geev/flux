use semver::Version;

use crate::model::version::Channel;

impl Channel {
    /// The channel a build belongs to: a pre-release version (`0.2.0-beta.1`) — Beta.
    pub fn of(version: &Version) -> Channel {
        if version.pre.is_empty() {
            Channel::Stable
        } else {
            Channel::Beta
        }
    }

    /// The settings' spelling (`"stable"`, `"beta"`).
    pub fn key(self) -> &'static str {
        match self {
            Channel::Stable => "stable",
            Channel::Beta => "beta",
        }
    }

    pub fn from_key(key: &str) -> Option<Channel> {
        match key {
            "stable" => Some(Channel::Stable),
            "beta" => Some(Channel::Beta),
            _ => None,
        }
    }
}
