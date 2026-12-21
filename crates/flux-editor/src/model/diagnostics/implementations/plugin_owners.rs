//! The owners of problems plugins publish, apart from the servers'.

/// The bit of the owners of plugins' problems: servers' ids count up from 0 and never have it.
const PLUGIN_OWNER: u64 = 1 << 63;

/// The owner of a plugin's problems in the documents: stable for the plugin's id (FNV-1a), with
/// the high bit set.
pub fn plugin_owner(plugin: &str) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in plugin.bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    PLUGIN_OWNER | (hash & !PLUGIN_OWNER)
}

/// Whether the problems of `owner` are a plugin's (not a server's).
pub fn is_plugin_owner(owner: u64) -> bool {
    owner & PLUGIN_OWNER != 0
}
