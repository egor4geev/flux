use std::path::Path;

use crate::services::install::{NodePaths, program_name};

impl NodePaths {
    /// `bin/node` and `lib/node_modules/npm` on macOS and Linux; `node.exe` and `node_modules\npm`
    /// at the top on Windows.
    pub(in crate::services::install) fn of(home: &Path, windows: bool) -> NodePaths {
        let (bin, modules) = match windows {
            true => (home.to_path_buf(), home.join("node_modules")),
            false => (home.join("bin"), home.join("lib").join("node_modules")),
        };
        NodePaths {
            node: bin.join(program_name("node", windows)),
            npm_cli: modules.join("npm").join("bin").join("npm-cli.js"),
            bin,
        }
    }
}
