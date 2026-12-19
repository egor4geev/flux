/// Bundled plugins that are part of Flux: they can't be turned off (Flux needs a theme).
const ESSENTIAL: &[&str] = &["flux.themes"];

/// Whether the plugin is part of Flux ([`ESSENTIAL`]).
pub(in crate::plugins) fn is_essential(id: &str) -> bool {
    ESSENTIAL.contains(&id)
}

#[cfg(test)]
pub(in crate::plugins) mod tests {
    use crate::plugins::PluginStatus;
    use crate::plugins::model::manager::{Shown, manifest_lines, permission_lines};
    use flux_plugin::install::{Candidate, CandidateKind};
    use flux_plugin::log::PluginLog;
    use flux_plugin::manifest::Manifest;
    use flux_plugin::registry::{PluginEntry, PluginFiles, PluginSource};
    use std::path::PathBuf;
    use std::sync::Arc;

    pub(in crate::plugins) fn candidate(manifest: &str, kind: CandidateKind) -> Candidate {
        let manifest = Manifest::parse(manifest).unwrap();
        Candidate {
            entry: PluginEntry {
                manifest,
                files: PluginFiles::Embedded(&[]),
                source: PluginSource::Installed,
                locales: Default::default(),
                problem: None,
            },
            path: PathBuf::from("/tmp/hello"),
            kind,
        }
    }

    #[test]
    fn the_service_helpers_and_tools_read_in_plain_words() {
        let platform = flux_plugin::manifest::helper_platform().unwrap_or("macos-aarch64");
        let manifest = Manifest::parse(&format!(
            "id = \"someone.chat\"\nname = \"Chat\"\nversion = \"1.0.0\"\napi = \"0.5\"\n\
             service = true\n\n[[helpers]]\nname = \"chat-helper\"\n\
             [helpers.platforms.{platform}]\nurl = \"https://github.com/someone/chat/x.gz\"\n\
             sha256 = \"{}\"\n\n[[tools]]\nname = \"read_chat\"\ntitle = \"Read a chat\"\n\
             description = \"Reads.\"\n\n[[tools]]\nname = \"reply\"\ntitle = \"Reply\"\n\
             description = \"Replies.\"\nwrite = true\n",
            "a".repeat(64)
        ))
        .unwrap();
        let lines: Vec<(String, bool)> = manifest_lines(&manifest, &|text| text.to_string())
            .into_iter()
            .map(|line| (line.text, line.broad))
            .collect();
        let expected = |text: &str, broad| (text.to_string(), broad);
        if flux_plugin::manifest::helper_platform().is_some() {
            assert_eq!(
                lines[0],
                expected(
                    "Download and run its own program chat-helper (github.com)",
                    true
                )
            );
        }
        let rest = &lines[lines.len() - 3..];
        assert_eq!(
            rest,
            [
                expected("Keep working in the background while Flux is open", false),
                expected("Give agents tools: Read a chat", false),
                expected("Give agents tools that ask you before acting: Reply", false),
            ]
        );
    }

    pub(in crate::plugins) const HELLO: &str = r#"
id = "someone.hello"
name = "Hello"
version = "1.2.0"
api = "0.2"
authors = ["Someone", "Another"]
"#;

    pub(in crate::plugins) fn lines(permissions: &str) -> Vec<(String, bool)> {
        let manifest =
            Manifest::parse(&format!("{HELLO}\n[permissions]\n{permissions}\n")).unwrap();
        permission_lines(&manifest.permissions)
            .into_iter()
            .map(|line| (line.text, line.broad))
            .collect()
    }

    #[test]
    fn permissions_read_in_plain_words() {
        // Worded for the system: Windows says "this computer".
        let server = if cfg!(windows) {
            "Accept connections from programs on this computer"
        } else {
            "Accept connections from programs on this Mac"
        };
        assert_eq!(
            lines(
                "project = \"write\"\nnetwork = [\"api.tracker.yandex.net\", \"*.yandex.ru\"]\n\
                 server = true\nprocesses = [\"git\", \"gh\"]\n\
                 folders = [{ path = \"~/.config/gh\" }, { path = \"/tmp/x\", access = \"write\" }]"
            ),
            [
                (
                    "Read, search and change the files of the project".into(),
                    false
                ),
                (
                    "Connect to api.tracker.yandex.net, *.yandex.ru".into(),
                    false
                ),
                (server.into(), false),
                ("Run programs: git, gh".into(), false),
                ("Read the folder ~/.config/gh".into(), false),
                ("Read and change the folder /tmp/x".into(), false),
            ]
        );
    }

    #[test]
    fn search_finds_names_ids_and_authors() {
        let entry = candidate(HELLO, CandidateKind::Archive).entry;
        let shown = Shown {
            id: "someone.hello".into(),
            entry: Arc::new(entry),
            status: PluginStatus::Disabled,
            log: PluginLog::memory(),
        };
        assert!(shown.matches(""));
        assert!(shown.matches("hel"));
        assert!(shown.matches("SOMEONE.H"));
        assert!(shown.matches("another"));
        assert!(!shown.matches("todo"));
        assert!(!shown.on());
    }
}
