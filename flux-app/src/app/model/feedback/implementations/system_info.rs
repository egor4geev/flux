use crate::app::model::feedback::SystemInfo;

impl SystemInfo {
    /// The facts as lines of English text, as JetBrains' Copy and Close: About → Copy, the top of
    /// a crash report.
    pub fn to_text(&self) -> String {
        let mut lines = vec![format!("Flux {}", self.version)];
        lines.extend(
            [&self.macos, &self.hardware]
                .into_iter()
                .filter(|line| !line.is_empty())
                .cloned(),
        );
        if !self.language.is_empty() {
            lines.push(format!("UI language: {}", self.language));
        }
        if !self.look.is_empty() {
            lines.push(format!("Theme: {}", self.look));
        }
        if !self.agents.is_empty() {
            let agents: Vec<String> = self
                .agents
                .iter()
                .map(|(name, state)| format!("{name} {state}"))
                .collect();
            lines.push(format!("Agents: {}", agents.join(", ")));
        }
        if !self.plugins.is_empty() {
            lines.push("Plugins:".to_string());
            lines.extend(self.plugin_lines().map(|line| format!("    {line}")));
        }
        lines.join("\n")
    }

    /// The plugins as the bug form's field takes them: one per line.
    pub(in crate::app::model::feedback) fn plugins_field(&self) -> String {
        if self.plugins.is_empty() {
            return "No plugins besides the built-in ones".to_string();
        }
        self.plugin_lines().collect::<Vec<_>>().join("\n")
    }

    fn plugin_lines(&self) -> impl Iterator<Item = String> + '_ {
        self.plugins
            .iter()
            .map(|(id, version)| format!("{id} {version}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pair(name: &str, state: &str) -> (String, String) {
        (name.to_string(), state.to_string())
    }

    #[test]
    fn the_text_says_only_what_is_shown() {
        let info = SystemInfo {
            version: "0.10.0 (4f2c19a)".to_string(),
            macos: "macOS 27.0 (26A5388)".to_string(),
            hardware: "Apple M3 Pro, arm64, 36 GB".to_string(),
            language: "English".to_string(),
            look: "Native Dark, scale 100%".to_string(),
            agents: vec![
                pair("Claude Code CLI", "2.1.187"),
                pair("Codex CLI", "not installed"),
            ],
            plugins: vec![pair("flux.rust", "0.1.0")],
        };
        let lines = [
            "Flux 0.10.0 (4f2c19a)",
            "macOS 27.0 (26A5388)",
            "Apple M3 Pro, arm64, 36 GB",
            "UI language: English",
            "Theme: Native Dark, scale 100%",
            "Agents: Claude Code CLI 2.1.187, Codex CLI not installed",
            "Plugins:",
            "    flux.rust 0.1.0",
        ];
        assert_eq!(info.to_text(), lines.join("\n"));
    }

    #[test]
    fn what_isnt_known_takes_no_line() {
        let info = SystemInfo {
            version: "0.10.0".to_string(),
            macos: "macOS 27.0".to_string(),
            ..SystemInfo::default()
        };
        assert_eq!(info.to_text(), "Flux 0.10.0\nmacOS 27.0");
    }
}
