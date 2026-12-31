//! `.flux/debug.toml`: the debug adapters of a project, its own and changes to those Flux knows.
//!
//! ```toml
//! [[adapters]]
//! id = "php"
//! name = "PHP · Xdebug"
//! programs = ["php"]
//! extensions = ["php"]
//! command = "node"
//! args = ["tools/php-debug/phpDebug.js", "--server={port}"]
//! arguments = { program = "{program}", cwd = "{cwd}", port = 0 }
//!
//! [[adapters]]
//! id = "debugpy"
//! arguments = { justMyCode = false }
//! ```

mod structs {
    pub(super) mod document;
    pub(super) mod entry;
}

mod implementations {
    pub(super) mod reading;
}

pub use implementations::reading::DEBUG_CONFIG_REL_PATH;
use structs::document::Document;
use structs::entry::Entry;
