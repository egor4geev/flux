use std::path::Path;

use crate::api::ProjectAccess;
use crate::model::manifest::Permissions;

impl Permissions {
    /// Nothing beyond what every plugin may do.
    pub fn is_empty(&self) -> bool {
        self.project == ProjectAccess::None
            && self.network.is_empty()
            && !self.server
            && self.processes.is_empty()
            && !self.terminal
            && self.folders.is_empty()
            && !self.claude
            && !self.claude_remote
            && !self.tasks
            && !self.automations
    }

    /// Whether a request may go to `host`: a name or an IP address, without the port (IPv6 with
    /// or without brackets).
    pub fn allows_host(&self, host: &str) -> bool {
        let host = host
            .trim_start_matches('[')
            .trim_end_matches(']')
            .trim_end_matches('.')
            .to_ascii_lowercase();
        self.network.iter().any(|allowed| match allowed.as_str() {
            "*" => true,
            "localhost" => matches!(host.as_str(), "localhost" | "127.0.0.1" | "::1"),
            pattern => match pattern.strip_prefix("*.") {
                Some(domain) => {
                    host == domain
                        || host
                            .strip_suffix(domain)
                            .is_some_and(|sub| sub.ends_with('.'))
                }
                None => host == pattern,
            },
        })
    }

    /// Any host at all.
    pub fn any_host(&self) -> bool {
        self.network.iter().any(|host| host == "*")
    }

    /// Whether the plugin may run `program`: a name looked up in `PATH`, or a path — its file
    /// name is what the manifest lists.
    pub fn allows_program(&self, program: &str) -> bool {
        let name = Path::new(program)
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        !name.is_empty()
            && self
                .processes
                .iter()
                .any(|allowed| allowed == "*" || *allowed == name)
    }

    /// Any program at all.
    pub fn any_program(&self) -> bool {
        self.processes.iter().any(|program| program == "*")
    }
}
