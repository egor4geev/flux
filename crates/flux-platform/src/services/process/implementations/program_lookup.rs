use std::ffi::OsStr;
use std::path::{Path, PathBuf};

/// A file the system runs as a program: one with an executable bit (a link to one counts:
/// Homebrew's programs are links); on Windows — one with an extension `PATHEXT` lists.
pub fn is_executable(file: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::metadata(file)
            .is_ok_and(|meta| meta.is_file() && meta.permissions().mode() & 0o111 != 0)
    }
    #[cfg(windows)]
    {
        let extension = file.extension().map(|ext| ext.to_string_lossy());
        file.is_file()
            && extension.is_some_and(|ext| {
                path_extensions().any(|known| known[1..].eq_ignore_ascii_case(&ext))
            })
    }
}

/// The files a program name may be in one folder: the name itself, and on Windows a bare name with
/// each extension of `PATHEXT` (`cargo` → `cargo.exe`, `npx` → `npx.cmd`).
pub fn program_files(dir: &Path, program: &str) -> Vec<PathBuf> {
    let mut files = vec![dir.join(program)];
    if cfg!(windows) && Path::new(program).extension().is_none() {
        files.extend(path_extensions().map(|ext| dir.join(format!("{program}{ext}"))));
    }
    files
}

/// The program a name stands for in the folders of `path` (a `PATH` value), first found first.
pub fn find_in_path(program: &str, path: &OsStr) -> Option<PathBuf> {
    std::env::split_paths(path)
        .filter(|dir| !dir.as_os_str().is_empty())
        .flat_map(|dir| program_files(&dir, program))
        .find(|file| is_executable(file))
}

/// Where Windows installers put programs: `%ProgramFiles%` (and its 64- and 32-bit variants), then
/// the per-user `%LOCALAPPDATA%\Programs` (Git for Windows installed for one user goes there).
/// Empty elsewhere.
pub fn program_dirs() -> Vec<PathBuf> {
    if !cfg!(windows) {
        return Vec::new();
    }
    let mut dirs: Vec<PathBuf> = Vec::new();
    let found = ["ProgramFiles", "ProgramW6432", "ProgramFiles(x86)"]
        .into_iter()
        .filter_map(std::env::var_os)
        .map(PathBuf::from)
        .chain(std::env::var_os("LOCALAPPDATA").map(|dir| PathBuf::from(dir).join("Programs")));
    for dir in found {
        if !dir.as_os_str().is_empty() && !dirs.contains(&dir) {
            dirs.push(dir);
        }
    }
    dirs
}

/// Windows' program extensions, `.exe` first: `PATHEXT`, lowercased.
fn path_extensions() -> impl Iterator<Item = String> {
    let extensions = std::env::var("PATHEXT").unwrap_or_default();
    let extensions = if extensions.is_empty() {
        ".COM;.EXE;.BAT;.CMD".to_string()
    } else {
        extensions
    };
    extensions
        .split(';')
        .filter(|ext| ext.len() > 1 && ext.starts_with('.'))
        .map(str::to_ascii_lowercase)
        .collect::<Vec<_>>()
        .into_iter()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn programs_are_found_in_the_path() {
        let dir = std::env::temp_dir().join(format!("flux-platform-path-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        #[cfg(unix)]
        let program = {
            use std::os::unix::fs::PermissionsExt;
            let program = dir.join("tool");
            std::fs::write(&program, "#!/bin/sh\n").unwrap();
            std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
            program
        };
        #[cfg(windows)]
        let program = {
            let program = dir.join("tool.cmd");
            std::fs::write(&program, "@echo off\r\n").unwrap();
            program
        };
        std::fs::write(dir.join("text"), "").unwrap();
        let path = std::env::join_paths([Path::new("/nowhere"), &dir]).unwrap();
        assert_eq!(find_in_path("tool", &path), Some(program));
        assert_eq!(find_in_path("text", &path), None);
        assert_eq!(find_in_path("missing", &path), None);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
