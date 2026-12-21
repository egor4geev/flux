use lsp_types::{DiagnosticServerCapabilities, ServerCapabilities};

/// The `identifier` of the server's pulled diagnostics, if it has them (`diagnosticProvider`);
/// `Some(None)` — it has them without an identifier.
pub fn provider(capabilities: &ServerCapabilities) -> Option<Option<String>> {
    capabilities
        .diagnostic_provider
        .as_ref()
        .map(|provider| match provider {
            DiagnosticServerCapabilities::Options(options) => options.identifier.clone(),
            DiagnosticServerCapabilities::RegistrationOptions(options) => {
                options.diagnostic_options.identifier.clone()
            }
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn the_provider_and_its_identifier() {
        let capabilities: ServerCapabilities = serde_json::from_value(json!({
            "diagnosticProvider": {
                "identifier": "eslint",
                "interFileDependencies": false,
                "workspaceDiagnostics": false,
            },
        }))
        .unwrap();
        assert_eq!(provider(&capabilities), Some(Some("eslint".into())));
        assert_eq!(provider(&ServerCapabilities::default()), None);
    }
}
