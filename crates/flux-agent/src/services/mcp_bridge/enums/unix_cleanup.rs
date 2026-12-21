#[cfg(unix)]
pub(in crate::services::mcp_bridge) enum UnixCleanup {
    Socket(std::path::PathBuf),
    FifoDir {
        dir: std::path::PathBuf,
        req: std::path::PathBuf,
        res: std::path::PathBuf,
    },
}
