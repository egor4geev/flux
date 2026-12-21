/// Thermal pressure reported by the host platform, shared across domains without coupling to
/// `flux-flow` or `app::power`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum PowerThermalLevel {
    #[default]
    Nominal,
    Fair,
    Serious,
    Critical,
}
