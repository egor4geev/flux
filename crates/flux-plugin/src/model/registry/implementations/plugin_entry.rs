use std::borrow::Cow;

use crate::model::registry::PluginEntry;

impl PluginEntry {
    pub fn id(&self) -> &str {
        &self.manifest.id
    }

    /// The component's bytes; none for a plugin without code or when the file is missing.
    pub fn wasm(&self) -> Option<Cow<'static, [u8]>> {
        self.files.read(self.manifest.wasm.as_deref()?)
    }

    /// A string of the manifest (the name, a command's title) in the interface language.
    pub fn translate<'a>(&'a self, language: &str, text: &'a str) -> &'a str {
        self.locales.translate(language, text)
    }
}
