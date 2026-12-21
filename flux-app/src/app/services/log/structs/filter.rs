use log::LevelFilter;

/// The levels: Info for Flux's own records (`flux`, `flux_lsp`…), Warn for the rest (gpui,
/// wasmtime…); `FLUX_LOG` changes them.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::app::services::log) struct Filter {
    pub(in crate::app::services::log) flux: LevelFilter,
    pub(in crate::app::services::log) other: LevelFilter,
    /// `target=level`: a target and the ones under it (`gpui` — `gpui::window` too).
    pub(in crate::app::services::log) rules: Vec<(String, LevelFilter)>,
}
