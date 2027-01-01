use flux_base::telemetry::{EnvironmentUpdate, update_environment};
use flux_plugin::registry::PluginSource;

use crate::model::store::PluginState;

impl PluginState {
    pub(super) fn report_plugins(plugins: &[Self]) {
        update_environment(plugin_profile(plugins.iter().map(|p| (p.id(), p.source()))));
    }
    pub(super) fn record_command(&self) {
        if official_plugin(self.id(), self.source()) {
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

fn official_plugin(id: &str, source: PluginSource) -> bool {
    source != PluginSource::Dev && flux_base::telemetry::is_official_plugin_id(id)
}

fn plugin_profile<'a>(plugins: impl Iterator<Item = (&'a str, PluginSource)>) -> EnvironmentUpdate {
    use flux_base::telemetry::CustomPluginsBucket;
    let mut ids = Vec::new();
    let mut custom = 0;
    for (id, source) in plugins {
        if source == PluginSource::Bundled {
            continue;
        }
        if official_plugin(id, source) {
            ids.push(id.to_owned());
        } else {
            custom += 1;
        }
    }
    EnvironmentUpdate {
        official_plugins: Some(ids),
        custom_plugins_bucket: Some(match custom {
            0 => CustomPluginsBucket::Zero,
            1..=2 => CustomPluginsBucket::OneToTwo,
            _ => CustomPluginsBucket::ThreePlus,
        }),
        ..Default::default()
    }
}

#[test]
fn bundled_manifests_are_not_installations() -> Result<(), Box<dyn std::error::Error>> {
    let mut ids = Vec::new();
    for dir in
        std::fs::read_dir(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../plugins"))?
    {
        let path = dir?.path().join("flux-plugin.toml");
        if path.is_file() {
            ids.push(
                flux_plugin::manifest::Manifest::parse(&std::fs::read_to_string(path)?)
                    .map_err(|e| format!("{e:?}"))?
                    .id,
            );
        }
    }
    assert!(ids.iter().any(|id| id == "flux.todo"));
    let update = plugin_profile(ids.iter().map(|id| (id.as_str(), PluginSource::Bundled)));
    assert_eq!(update.official_plugins, Some(vec![]));
    assert_eq!(
        update.custom_plugins_bucket,
        Some(flux_base::telemetry::CustomPluginsBucket::Zero)
    );
    Ok(())
}

#[test]
fn dev_id_collision_is_custom() {
    let update = plugin_profile(
        [
            ("flux.rust", PluginSource::Dev),
            ("flux.vue", PluginSource::Installed),
        ]
        .into_iter(),
    );
    assert_eq!(update.official_plugins, Some(vec!["flux.vue".to_owned()]));
    assert_eq!(
        update.custom_plugins_bucket,
        Some(flux_base::telemetry::CustomPluginsBucket::OneToTwo)
    );
}

#[test]
fn catalog_commands_exclude_dev() {
    assert!(official_plugin("flux.fluxgram", PluginSource::Installed));
    assert!(official_plugin("flux.todo", PluginSource::Bundled));
    assert!(!official_plugin("flux.fluxgram", PluginSource::Dev));
    assert!(!official_plugin("custom", PluginSource::Installed));
}
