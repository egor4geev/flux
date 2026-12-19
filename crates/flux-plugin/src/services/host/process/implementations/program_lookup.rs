//! Finding a program in the `PATH`.

use std::path::{Path, PathBuf};

/// The program to run: a path (with a slash) as it is, relative to `cwd`; a name looked up in
/// `path`.
pub(in crate::services::host::process) fn find_program(
    program: &str,
    path: &str,
    cwd: &Path,
) -> Result<PathBuf, String> {
    if program.contains('/') || (cfg!(windows) && program.contains('\\')) {
        let file = cwd.join(program);
        return if is_executable(&file) {
            Ok(file)
        } else {
            Err(format!("{program} isn't a program"))
        };
    }
    std::env::split_paths(path)
        .filter(|dir| !dir.as_os_str().is_empty())
        .flat_map(|dir| flux_platform::process::program_files(&dir, program))
        .find(|file| is_executable(file))
        .ok_or_else(|| format!("{program} isn't found (PATH: {path})"))
}

fn is_executable(file: &Path) -> bool {
    flux_platform::process::is_executable(file)
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    #[cfg(unix)]
    use std::os::unix::fs::PermissionsExt;

    #[cfg(unix)]
    #[test]
    fn programs_are_found_in_the_path() {
        let dir = crate::tests::temp_dir("find-program");
        let program = dir.join("tool");
        std::fs::write(&program, "#!/bin/sh\n").unwrap();
        std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
        std::fs::write(dir.join("text"), "").unwrap();
        let path = format!("/nowhere:{}", dir.display());
        assert_eq!(
            find_program("tool", &path, Path::new("/")).unwrap(),
            program
        );
        assert!(find_program("text", &path, Path::new("/")).is_err());
        assert!(
            find_program("missing", &path, Path::new("/"))
                .unwrap_err()
                .contains("PATH")
        );
        assert_eq!(
            find_program("./tool", "", &dir).unwrap(),
            dir.join("./tool")
        );
        assert_eq!(
            find_program(&program.to_string_lossy(), "", Path::new("/")).unwrap(),
            program
        );
    }
}
