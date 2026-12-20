use std::path::{Path, PathBuf};

use flux_flow::FlowId;

/// Ensures an isolated, empty working directory `<storage_dir>/sandbox/<flow_id>` exists for
/// tainted or global runs so the agent never inspects the user's open project files.
pub(in crate::flows::services::host) fn sandbox_dir_for_flow(
    storage_dir: &Path,
    flow_id: &FlowId,
) -> Result<PathBuf, String> {
    let dir = storage_dir.join("sandbox").join(flow_id.as_str());
    std::fs::create_dir_all(&dir).map_err(|err| {
        format!(
            "Failed to create flow sandbox folder {}: {err}",
            dir.display()
        )
    })?;
    Ok(dir)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sandbox_dir_isolates_per_flow_id() {
        let dir =
            std::env::temp_dir().join(format!("flux-flow-sandbox-test-{}", std::process::id()));
        let path = sandbox_dir_for_flow(&dir, &FlowId::from("telegram-responder")).unwrap();
        assert!(path.is_dir());
        assert_eq!(path, dir.join("sandbox").join("telegram-responder"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
