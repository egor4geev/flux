//! A plugin's log: the last lines in memory (Settings → Plugins → the plugin → Log) and a file on
//! disk (`paths::logs_dir()/<id>.log`). The plugin writes through the `log` interface and its
//! stdout and stderr; Flux adds what happens to the plugin (started, stopped, the build of a
//! plugin under development).

/// The structs, one per file.
mod structs {
    pub(super) mod inner;
    pub(super) mod plugin_log;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod plugin_log;
    pub(super) mod timestamps;
}

pub use implementations::plugin_log::MAX_LINES;
pub use structs::plugin_log::PluginLog;

use implementations::timestamps::stamp;
use structs::inner::Inner;

pub use crate::api::LogLine;
pub use crate::api::log::Level;
