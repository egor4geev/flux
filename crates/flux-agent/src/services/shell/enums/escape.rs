#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub(in crate::services::shell) enum Escape {
    #[default]
    None,
    Start,
    Csi,
    Osc,
    OscEsc,
    Single,
}
