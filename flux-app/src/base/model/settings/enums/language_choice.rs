/// The interface language: the system's (the first of its preferred languages Flux speaks), or one
/// chosen. `FLUX_LANG` still wins (scenarios, screenshots).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum LanguageChoice {
    #[default]
    System,
    English,
    Russian,
}
