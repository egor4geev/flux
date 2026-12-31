use std::env;

use serde_json::Value;

// --- Pure helpers ---

/// `{arch}` in GitHub asset names: `aarch64`, `x86_64`.
pub(in crate::services::install) fn github_arch() -> Option<&'static str> {
    match env::consts::ARCH {
        arch @ ("aarch64" | "x86_64") => Some(arch),
        _ => None,
    }
}

/// This system as the archives of a recipe are named: `macos-aarch64`.
pub(in crate::services::install) fn system() -> &'static str {
    match (env::consts::OS, env::consts::ARCH) {
        ("macos", "aarch64") => "macos-aarch64",
        ("macos", "x86_64") => "macos-x86_64",
        ("windows", "aarch64") => "windows-aarch64",
        ("windows", "x86_64") => "windows-x86_64",
        ("linux", "aarch64") => "linux-aarch64",
        ("linux", "x86_64") => "linux-x86_64",
        _ => "",
    }
}

/// Node.js's names for this system: (`darwin`, `arm64`).
pub(in crate::services::install) fn node_platform() -> Option<(&'static str, &'static str)> {
    let os = match env::consts::OS {
        "macos" => "darwin",
        "linux" => "linux",
        "windows" => "win",
        _ => return None,
    };
    let arch = match env::consts::ARCH {
        "aarch64" => "arm64",
        "x86_64" => "x64",
        _ => return None,
    };
    Some((os, arch))
}

pub(in crate::services::install) fn expand_asset(pattern: &str, arch: &str, tag: &str) -> String {
    // The version goes first: a tag is GitHub's text, and isn't read for places again.
    let version = tag.strip_prefix('v').unwrap_or(tag);
    (pattern.replace("{arch}", arch))
        .replace("{version}", version)
        .replace("{tag}", tag)
}

/// The download URL and size of the asset named `name` in a GitHub release.
pub(in crate::services::install) fn find_asset(
    release: &Value,
    name: &str,
) -> Option<(String, Option<u64>)> {
    release["assets"].as_array()?.iter().find_map(|asset| {
        (asset["name"].as_str()? == name).then(|| {
            let url = asset["browser_download_url"].as_str()?.to_string();
            Some((url, asset["size"].as_u64()))
        })?
    })
}

/// The SHA-256 GitHub says the asset `name` has; older releases have none.
pub(in crate::services::install) fn asset_digest(
    release: &Value,
    name: &str,
) -> Result<Option<String>, String> {
    let assets = release["assets"].as_array().into_iter().flatten();
    let asset = assets.into_iter().find(|asset| asset["name"] == name);
    match asset.and_then(|asset| asset["digest"].as_str()) {
        None => Ok(None),
        Some(digest) => (digest.strip_prefix("sha256:"))
            .map(|sum| Some(sum.to_string()))
            .ok_or_else(|| format!("Unknown checksum of {name}")),
    }
}

/// The newest LTS in Node.js's `index.json` with a tarball for `os`-`arch` (`darwin`, `arm64`).
pub(in crate::services::install) fn latest_lts(
    index: &str,
    os: &str,
    arch: &str,
) -> Option<String> {
    let releases: Vec<Value> = serde_json::from_str(index).ok()?;
    // index.json names macOS tarballs "osx-arm64-tar", Windows zips "win-arm64-zip", Linux
    // tarballs "linux-arm64".
    let file = match os {
        "darwin" => format!("osx-{arch}-tar"),
        "win" => format!("win-{arch}-zip"),
        os => format!("{os}-{arch}"),
    };
    releases.iter().find_map(|release| {
        let lts = !matches!(release["lts"], Value::Bool(false) | Value::Null);
        let has_file = release["files"]
            .as_array()?
            .iter()
            .any(|f| f.as_str() == Some(file.as_str()));
        (lts && has_file).then(|| release["version"].as_str().map(str::to_string))?
    })
}

/// The checksum of `file` in a `SHASUMS256.txt` (`<hex>  <file>` lines).
pub(in crate::services::install) fn shasum_for<'a>(
    shasums: &'a str,
    file: &str,
) -> Option<&'a str> {
    shasums.lines().find_map(|line| {
        let mut parts = line.split_whitespace();
        let hash = parts.next()?;
        let name = parts.next()?.trim_start_matches('*');
        (name == file).then_some(hash)
    })
}

/// The module version in `go version -m` output (`\tmod\tgolang.org/x/tools/gopls\tv0.20.0\t…`).
pub(in crate::services::install) fn module_version(output: &str) -> Option<String> {
    output.lines().find_map(|line| {
        let mut parts = line.split_whitespace();
        (parts.next()? == "mod").then(|| parts.nth(1).map(str::to_string))?
    })
}

/// The keys `go install` needs for `package` on `system`. Delve has Windows on ARM behind a tag of its
/// build; without it the build ends with an error about the name of a package.
pub(in crate::services::install) fn go_tags(
    package: &str,
    system: &str,
) -> &'static [&'static str] {
    match package.starts_with("github.com/go-delve/delve/") && system == "windows-aarch64" {
        true => &["-tags", "exp.winarm64"],
        false => &[],
    }
}

/// The archive of a Node.js release: a `.tar.xz`, on Windows a `.zip`.
pub(in crate::services::install) fn node_archive(version: &str, os: &str, arch: &str) -> String {
    let extension = if os == "win" { "zip" } else { "tar.xz" };
    format!("node-{version}-{os}-{arch}.{extension}")
}

/// The Windows asset of a release whose macOS one follows a known naming convention:
/// - Rust target triples (`ruff-{arch}-apple-darwin.tar.gz`, `rust-analyzer-{arch}-apple-darwin.gz`)
///   become `{stem}-pc-windows-msvc.zip`;
/// - `-mac-` archives (`clangd-mac-{tag}.zip`) become `-windows-` (`clangd-windows-{tag}.zip`).
///
/// Other names are unknown: Flux can't install such a server on Windows.
pub(in crate::services::install) fn windows_asset(asset: &str) -> Option<String> {
    if let Some((stem, _)) = asset.split_once("-apple-darwin") {
        return Some(format!("{stem}-pc-windows-msvc.zip"));
    }
    if let Some((prefix, suffix)) = asset.split_once("-mac-") {
        return Some(format!("{prefix}-windows-{suffix}"));
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn asset_names_and_release_lookup() {
        assert_eq!(
            expand_asset("ruff-{arch}-apple-darwin.tar.gz", "aarch64", "0.16.10"),
            "ruff-aarch64-apple-darwin.tar.gz"
        );
        assert_eq!(
            expand_asset("shellcheck-{tag}.darwin.{arch}.tar.xz", "x86_64", "v0.11.0"),
            "shellcheck-v0.11.0.darwin.x86_64.tar.xz"
        );
        let release = json!({
            "tag_name": "0.10.0",
            "assets": [
                { "name": "taplo-darwin-aarch64.gz", "size": 10,
                  "browser_download_url": "https://example.com/a" },
                { "name": "taplo-darwin-x86_64.gz", "size": 20,
                  "browser_download_url": "https://example.com/b" },
            ],
        });
        assert_eq!(
            find_asset(&release, "taplo-darwin-x86_64.gz"),
            Some(("https://example.com/b".to_string(), Some(20)))
        );
        assert_eq!(find_asset(&release, "taplo-linux.gz"), None);
    }

    #[test]
    fn node_lts_and_checksums() {
        let index = json!([
            { "version": "v26.1.0", "lts": false, "files": ["osx-arm64-tar", "linux-x64"] },
            { "version": "v24.21.0", "lts": "Krypton", "files": ["osx-x64-tar", "linux-x64"] },
            { "version": "v24.20.0", "lts": "Krypton", "files": ["osx-arm64-tar"] },
        ])
        .to_string();
        // The newest LTS that has a build for the system.
        assert_eq!(
            latest_lts(&index, "darwin", "x64").as_deref(),
            Some("v24.21.0")
        );
        assert_eq!(
            latest_lts(&index, "darwin", "arm64").as_deref(),
            Some("v24.20.0")
        );
        assert_eq!(
            latest_lts(&index, "linux", "x64").as_deref(),
            Some("v24.21.0")
        );
        assert_eq!(latest_lts(&index, "linux", "arm64"), None);
        assert_eq!(latest_lts("not json", "darwin", "arm64"), None);

        let shasums =
            "aaa  node-v24.21.0-darwin-arm64.tar.gz\nbbb  node-v24.21.0-darwin-arm64.tar.xz\n";
        assert_eq!(
            shasum_for(shasums, "node-v24.21.0-darwin-arm64.tar.xz"),
            Some("bbb")
        );
        assert_eq!(shasum_for(shasums, "node-v24.21.0-darwin-x64.tar.xz"), None);
    }

    #[test]
    fn delve_is_built_for_windows_on_arm() {
        let delve = "github.com/go-delve/delve/cmd/dlv";
        assert_eq!(go_tags(delve, "windows-aarch64"), ["-tags", "exp.winarm64"]);
        assert!(go_tags(delve, "windows-x86_64").is_empty());
        assert!(go_tags("golang.org/x/tools/gopls", "windows-aarch64").is_empty());
    }

    #[test]
    fn go_module_version() {
        let output = "/x/gopls: go1.27.1\n\tpath\tgolang.org/x/tools/gopls\n\tmod\tgolang.org/x/tools/gopls\tv0.20.0\th1:abc=\n\tdep\tgithub.com/x\tv1.0.0\n";
        assert_eq!(module_version(output).as_deref(), Some("v0.20.0"));
        assert_eq!(module_version("nothing"), None);
    }
}
