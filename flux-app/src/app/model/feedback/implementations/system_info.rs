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
