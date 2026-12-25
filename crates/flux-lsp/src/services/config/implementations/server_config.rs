use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use flux_platform::process::Background;
use serde_json::Value;

use crate::api::Install;
use crate::install;
#[cfg(doc)]
use crate::services::config::Activation;
use crate::services::config::{
    SERVER_DIR, ServerConfig, is_executable, search_path, search_path_env,
};

impl ServerConfig {
    /// The executable: `command` looked up in `PATH` and, because an app started from Finder gets
    /// a minimal `PATH`, also in the usual install locations (`~/.cargo/bin`, `~/go/bin`,
    /// `/opt/homebrew/bin`, `/usr/local/bin`, rustup's bin), then among the servers Flux installed
    /// ([`crate::install`]). `None` if it is not installed.
    pub fn resolve_command(&self) -> Option<PathBuf> {
        self.resolve_system_command()
            .or_else(|| install::installed_command(self))
    }

    /// The executable installed on the machine itself (`PATH` and the usual install locations),
    /// not by Flux; never for a server that names [`SERVER_DIR`].
    pub fn resolve_system_command(&self) -> Option<PathBuf> {
        if self.uses_server_dir() {
            return None;
        }
        self.resolve_command_in(
            search_path(),
            flux_platform::process::is_macos_dev_tool_stub,
        )
    }

    fn resolve_command_in(
        &self,
        dirs: impl IntoIterator<Item = PathBuf>,
        is_stub: impl Fn(&Path) -> bool,
    ) -> Option<PathBuf> {
        let command = Path::new(&self.command);
        if command.components().count() > 1 {
            return (is_executable(command) && !is_stub(command)).then(|| command.to_path_buf());
        }
        // On Windows a bare name is a `.exe` or a `.cmd`: `PATHEXT` says which.
        dirs.into_iter()
            .flat_map(|dir| flux_platform::process::program_files(&dir, &self.command))
            .find(|path| is_executable(path) && !is_stub(path))
            .filter(|path| !self.is_bare_rustup_proxy(path))
    }

    /// Whether the server is wanted in the project at `root` for a file whose nearest
    /// `package.json` is in `package_dir`: always, unless it has an [`Activation`].
    pub fn activated(&self, root: &Path, package_dir: Option<&Path>) -> bool {
        self.activation
            .as_ref()
            .is_none_or(|activation| activation.applies(root, package_dir))
    }

    /// The config names [`SERVER_DIR`] in its arguments, options or settings.
    pub fn uses_server_dir(&self) -> bool {
        let names = |value: &Option<Value>| {
            value
                .as_ref()
                .is_some_and(|value| value.to_string().contains(SERVER_DIR))
        };
        self.args.iter().any(|arg| arg.contains(SERVER_DIR))
            || names(&self.initialization_options)
            || names(&self.settings)
    }

    /// rustup puts a proxy for `rust-analyzer` next to itself whether or not the toolchain has the
    /// component; without it the proxy only prints an error. `rustup which` tells them apart.
    fn is_bare_rustup_proxy(&self, path: &Path) -> bool {
        let Some(Install::Rustup { component, .. }) = &self.install else {
            return false;
        };
        let Some(rustup) = path.parent().and_then(|dir| {
            flux_platform::process::program_files(dir, "rustup")
                .into_iter()
                .find(|rustup| is_executable(rustup))
        }) else {
            return false;
        };
        let has_component = Command::new(rustup)
            .background()
            .args(["which", component])
            .env("PATH", search_path_env())
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|status| status.success());
        !has_component
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures::server;

    #[test]
    fn commands_resolve_by_path_and_by_name() {
        let config = |command: &str| ServerConfig {
            command: command.to_string(),
            ..server("x", "x", &[], &[], &[])
        };
        // A program of the system, by its full path and by its name.
        let (full, name) = if cfg!(windows) {
            (r"C:\Windows\System32\cmd.exe", "cmd")
        } else {
            ("/bin/sh", "sh")
        };
        assert_eq!(config(full).resolve_command(), Some(PathBuf::from(full)));
        assert!(config(name).resolve_command().is_some());
        assert_eq!(config("/bin/no-such-server").resolve_command(), None);
        assert_eq!(config("no-such-server-flux").resolve_command(), None);
        // A directory is not an executable.
        assert_eq!(config("/bin").resolve_command(), None);
    }

    #[cfg(unix)]
    #[test]
    fn skips_dev_tool_stubs_when_developer_tools_are_missing() {
        use std::fs;
        use std::os::unix::fs::PermissionsExt;

        let root = tempfile::tempdir().unwrap();
        let stub_dir = root.path().join("usr-bin");
        let brew_dir = root.path().join("brew-bin");
        fs::create_dir_all(&stub_dir).unwrap();
        fs::create_dir_all(&brew_dir).unwrap();

        let make_bin = |dir: &Path, name: &str| {
            let path = dir.join(name);
            fs::write(&path, "#!/bin/sh\n").unwrap();
            fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
            path
        };
        let stub_clangd = make_bin(&stub_dir, "clangd");
        let brew_clangd = make_bin(&brew_dir, "clangd");

        let config = server("clangd", "clangd", &[], &[], &[]);
        // Without developer tools: skips stub_dir and finds brew_dir (or None if only stub_dir).
        let no_tools =
            |p: &Path| flux_platform::process::is_dev_tool_stub_in(p, &stub_dir, || false);
        assert_eq!(
            config.resolve_command_in([stub_dir.clone()], no_tools),
            None
        );
        assert_eq!(
            config.resolve_command_in([stub_dir.clone(), brew_dir.clone()], no_tools),
            Some(brew_clangd)
        );
        // Explicit path to stub is also rejected without developer tools.
        let explicit = server("clangd", &stub_clangd.to_string_lossy(), &[], &[], &[]);
        assert_eq!(explicit.resolve_command_in([], no_tools), None);

        // With developer tools present: stub_dir binary is accepted.
        let with_tools =
            |p: &Path| flux_platform::process::is_dev_tool_stub_in(p, &stub_dir, || true);
        assert_eq!(
            config.resolve_command_in([stub_dir.clone(), brew_dir], with_tools),
            Some(stub_clangd.clone())
        );
        assert_eq!(
            explicit.resolve_command_in([], with_tools),
            Some(stub_clangd)
        );
    }
}
