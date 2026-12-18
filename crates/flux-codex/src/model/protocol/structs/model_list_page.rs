use flux_agent::ModelOption;

/// Parsed page from `model/list`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ModelListPage {
    pub models: Vec<ModelOption>,
    pub default_model: Option<String>,
    pub next_cursor: Option<String>,
}
