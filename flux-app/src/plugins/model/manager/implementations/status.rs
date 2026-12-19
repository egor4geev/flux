use crate::i18n::trf;
use flux_plugin::registry::PluginEntry;

/// Why a plugin can't run, in the interface language: the registry's reasons are English.
pub(in crate::plugins) fn unavailable_reason(entry: &PluginEntry, reason: &str) -> String {
    let manifest = &entry.manifest;
    if !flux_plugin::supports_api(&manifest.api) {
        return trf(
            "Built for plugin API {0}; this Flux runs {1}",
            &[
                &manifest.api,
                &flux_plugin::SUPPORTED_API_VERSIONS.join(", "),
            ],
        );
    }
    match &manifest.wasm {
        Some(wasm) if reason == format!("The component {wasm} is missing") => {
            trf("The component {0} is missing", &[wasm])
        }
        _ => reason.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plugins::model::manager::{HELLO, candidate};
    use flux_plugin::install::CandidateKind;

    #[test]
    fn unavailable_reason_preserves_unknown_errors_and_explains_api_mismatch() {
        let mut entry = candidate(HELLO, CandidateKind::Archive).entry;
        assert_eq!(unavailable_reason(&entry, "unknown"), "unknown");
        entry.manifest.api = "99.0".into();
        assert!(unavailable_reason(&entry, "unknown").contains("99.0"));
    }
}
