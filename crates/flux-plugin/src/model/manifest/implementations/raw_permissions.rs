use crate::model::manifest::{ManifestError, Permissions, RawPermissions};

impl RawPermissions {
    pub(in crate::model::manifest) fn check(self) -> Result<Permissions, ManifestError> {
        let error = |message: String| Err(ManifestError(message));
        let mut network = Vec::new();
        for host in self.network {
            let host = host.trim().to_ascii_lowercase();
            let name = host.strip_prefix("*.").unwrap_or(&host);
            let valid = host == "*"
                || (!name.is_empty()
                    && name.chars().all(|c| {
                        c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | ':' | '[' | ']')
                    }));
            if !valid {
                return error(format!(
                    "permissions.network: \"{host}\" — a host, like \"api.example.com\" or \
                     \"*.example.com\", without a scheme, a port or a path"
                ));
            }
            network.push(host);
        }
        for program in &self.processes {
            if program.is_empty() || program.contains('/') || program.contains(char::is_whitespace)
            {
                return error(format!(
                    "permissions.processes: \"{program}\" — a program's name, like \"git\", or \"*\""
                ));
            }
        }
        for folder in &self.folders {
            // A full path of the system counts too: `C:\Users\me\notes` on Windows.
            if !(folder.path.starts_with("~/")
                || folder.path == "~"
                || folder.path.starts_with('/')
                || flux_platform::PathStyle::NATIVE.is_absolute(&folder.path))
            {
                return error(format!(
                    "permissions.folders: \"{}\" — an absolute path or one in the home folder \
                     (\"~/.config/…\")",
                    folder.path
                ));
            }
        }
        Ok(Permissions {
            project: self.project,
            network,
            server: self.server,
            processes: self.processes,
            terminal: self.terminal,
            folders: self.folders,
            claude: self.claude || self.agent,
            claude_remote: self.claude_remote || self.agent_remote,
            tasks: self.tasks,
            automations: self.automations,
        })
    }
}
