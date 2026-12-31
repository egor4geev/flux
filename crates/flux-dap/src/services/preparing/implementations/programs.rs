use std::net::{Ipv4Addr, TcpListener};
use std::path::Path;

use crate::api::DebugError;

/// A port nobody listens on now. The adapter takes it a moment later.
pub(in crate::services::preparing) fn free_port() -> Result<u16, DebugError> {
    TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
        .and_then(|listener| listener.local_addr())
        .map(|address| address.port())
        .map_err(|error| DebugError::Spawn(error.to_string()))
}

/// `program` as the project in `root` writes it: `tools/adapter` is its own, `node` is looked for.
pub(in crate::services::preparing) fn program_in(root: &Path, program: &str) -> String {
    match program.contains(['/', '\\']) && Path::new(program).is_relative() {
        true => root.join(program).to_string_lossy().into_owned(),
        false => program.to_string(),
    }
}
