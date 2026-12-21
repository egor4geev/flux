use std::path::Path;
use std::process::Command;

use flux_platform::process::Background;

use crate::services::install::WINDOWS;

pub(in crate::services::install) fn verify_sha256(
    file: &Path,
    expected: &str,
) -> Result<(), String> {
    let actual = sha256(file)?;
    match actual.eq_ignore_ascii_case(expected.trim()) {
        true => Ok(()),
        false => Err(format!(
            "Checksum mismatch for {}",
            file.file_name().unwrap_or_default().to_string_lossy()
        )),
    }
}

/// SHA-256 with `shasum` (macOS), `sha256sum` (Linux) or `certutil` (Windows).
pub(in crate::services::install) fn sha256(file: &Path) -> Result<String, String> {
    if WINDOWS {
        let output = Command::new("certutil")
            .background()
            .arg("-hashfile")
            .arg(file)
            .arg("SHA256")
            .output()
            .map_err(|err| format!("Can't compute a checksum: {err}"))?;
        return certutil_hash(&String::from_utf8_lossy(&output.stdout))
            .ok_or_else(|| "Can't compute a checksum".to_string());
    }
    let attempts: [(&str, &[&str]); 2] = [("shasum", &["-a", "256"]), ("sha256sum", &[])];
    for (tool, args) in attempts {
        if let Ok(output) = Command::new(tool)
            .background()
            .args(args)
            .arg(file)
            .output()
            && output.status.success()
        {
            let text = String::from_utf8_lossy(&output.stdout);
            if let Some(hash) = text.split_whitespace().next() {
                return Ok(hash.to_string());
            }
        }
    }
    Err("Can't compute a checksum".into())
}

/// The hash in `certutil -hashfile <file> SHA256` output: the line of hex digits (older Windows
/// put spaces between the bytes).
pub(in crate::services::install) fn certutil_hash(output: &str) -> Option<String> {
    output.lines().find_map(|line| {
        let hex: String = line.split_whitespace().collect();
        (hex.len() == 64 && hex.chars().all(|c| c.is_ascii_hexdigit()))
            .then(|| hex.to_ascii_lowercase())
    })
}
