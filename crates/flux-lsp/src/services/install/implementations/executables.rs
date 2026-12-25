use std::env;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

use crate::config::{search_path, search_path_env};

/// A tool (`go`, `rustup`, `shellcheck`) in the servers' search path.
pub(in crate::services::install) fn find_tool(name: &str) -> Option<PathBuf> {
    search_path()
        .into_iter()
        .flat_map(|dir| flux_platform::process::program_files(&dir, name))
        .find(|path| is_executable(path))
}

/// `dir` and then the servers' search path, as a `PATH` value.
pub(in crate::services::install) fn prepend_path(dir: &Path) -> OsString {
    let mut dirs = vec![dir.to_path_buf()];
    dirs.extend(env::split_paths(&search_path_env()));
    env::join_paths(dirs).unwrap_or_default()
}

pub(in crate::services::install) fn is_executable(path: &Path) -> bool {
    flux_platform::process::is_executable(path)
}

/// The command npm made for a package's `bin` under `home`: `node_modules/.bin/<bin>`, on Windows
/// its `.cmd`.
pub(in crate::services::install) fn npm_command(home: &Path, bin: &str, windows: bool) -> PathBuf {
    let bin_dir = home.join("node_modules").join(".bin");
    match windows {
        true => bin_dir.join(format!("{bin}.cmd")),
        false => bin_dir.join(bin),
    }
}

/// A program's file name: on Windows with `.exe` unless it has an extension.
pub(in crate::services::install) fn program_name(bin: &str, windows: bool) -> String {
    match windows && Path::new(bin).extension().is_none() {
        true => format!("{bin}.exe"),
        false => bin.to_string(),
    }
}

pub(in crate::services::install) fn last_line(text: &str) -> String {
    text.lines()
        .rev()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .unwrap_or_default()
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::install::{
        NodePaths, certutil_hash, latest_lts, node_archive, windows_asset,
    };

    #[test]
    fn windows_names_of_programs_and_downloads() {
        assert_eq!(
            windows_asset("rust-analyzer-{arch}-apple-darwin.gz").as_deref(),
            Some("rust-analyzer-{arch}-pc-windows-msvc.zip")
        );
        assert_eq!(
            windows_asset("ruff-{arch}-apple-darwin.tar.gz").as_deref(),
            Some("ruff-{arch}-pc-windows-msvc.zip")
        );
        assert_eq!(
            windows_asset("clangd-mac-{tag}.zip").as_deref(),
            Some("clangd-windows-{tag}.zip")
        );
        assert_eq!(windows_asset("taplo-darwin-{arch}.gz"), None);
        assert_eq!(windows_asset("shellcheck-{tag}.darwin.{arch}.tar.xz"), None);

        assert_eq!(program_name("gopls", true), "gopls.exe");
        assert_eq!(program_name("gopls", false), "gopls");
        assert_eq!(program_name("tool.cmd", true), "tool.cmd");
        let home = Path::new("servers").join("ts");
        assert_eq!(
            npm_command(&home, "typescript-language-server", true),
            home.join("node_modules")
                .join(".bin")
                .join("typescript-language-server.cmd")
        );
        assert_eq!(
            npm_command(&home, "pyright", false),
            home.join("node_modules").join(".bin").join("pyright")
        );

        let node = Path::new("node");
        let windows = NodePaths::of(node, true);
        assert_eq!(windows.node, node.join("node.exe"));
        assert_eq!(windows.bin, node);
        assert_eq!(
            windows.npm_cli,
            node.join("node_modules")
                .join("npm")
                .join("bin")
                .join("npm-cli.js")
        );
        let mac = NodePaths::of(node, false);
        assert_eq!(mac.node, node.join("bin").join("node"));
        assert_eq!(
            mac.npm_cli,
            node.join("lib")
                .join("node_modules")
                .join("npm")
                .join("bin")
                .join("npm-cli.js")
        );
        assert_eq!(
            node_archive("v24.1.0", "win", "arm64"),
            "node-v24.1.0-win-arm64.zip"
        );
        assert_eq!(
            node_archive("v24.1.0", "darwin", "arm64"),
            "node-v24.1.0-darwin-arm64.tar.xz"
        );
        let index = r#"[{ "version": "v24.1.0", "lts": "Krypton", "files": ["win-x64-zip", "osx-x64-tar"] }]"#;
        assert_eq!(latest_lts(index, "win", "x64").as_deref(), Some("v24.1.0"));
        assert_eq!(latest_lts(index, "win", "arm64"), None);

        let hash = "9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08";
        let output = format!(
            "SHA256 hash of C:\\x.zip:\r\n{hash}\r\nCertUtil: -hashfile command completed successfully.\r\n"
        );
        assert_eq!(certutil_hash(&output).as_deref(), Some(hash));
        let spaced = "9f 86 d0 81 88 4c 7d 65 9a 2f ea a0 c5 5a d0 15 a3 bf 4f 1b 2b 0b 82 2c d1 5d 6c 15 b0 f0 0a 08";
        assert_eq!(certutil_hash(spaced).as_deref(), Some(hash));
        assert_eq!(certutil_hash("CertUtil: error"), None);
    }
}
