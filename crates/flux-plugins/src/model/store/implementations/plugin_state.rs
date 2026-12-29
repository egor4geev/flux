use flux_plugin::registry::PluginSource;

use crate::model::store::PluginState;

impl PluginState {
    pub(super) fn record_command(&self) {
        if self.source() == PluginSource::Bundled {
            flux_base::telemetry::record(flux_base::telemetry::Metric::PluginOfficial);
        }
    }

    pub fn id(&self) -> &str {
        self.entry.id()
    }

    pub fn source(&self) -> PluginSource {
        self.entry.source
    }

    /// The manifest's string in the interface language.
    pub fn tr<'a>(&'a self, text: &'a str) -> &'a str {
        self.entry.translate(crate::i18n::lang_code(), text)
    }

    /// The plugin's name in the interface language.
    pub fn name(&self) -> &str {
        self.tr(&self.entry.manifest.name)
    }
}
