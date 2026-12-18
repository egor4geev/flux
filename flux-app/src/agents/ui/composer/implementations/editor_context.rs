use std::path::Path;

use crate::agents::ui::composer::{EditorContext, mention_path};

impl EditorContext {
    /// The mention the CLI expands: `@path`, `@path#L12`, `@path#L12-20`.
    pub fn mention(&self) -> String {
        let path = mention_path(&self.path);
        match self.lines {
            None => format!("@{path}"),
            Some((first, last)) if first == last => format!("@{path}#L{first}"),
            Some((first, last)) => format!("@{path}#L{first}-{last}"),
        }
    }

    /// The chip's label: "main.rs:12–20".
    pub(in crate::agents::ui::composer) fn label(&self) -> String {
        let name = Path::new(&self.path)
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| self.path.clone());
        match self.lines {
            None => name,
            Some((first, last)) if first == last => format!("{name}:{first}"),
            Some((first, last)) => format!("{name}:{first}–{last}"),
        }
    }
}
