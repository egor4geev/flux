/// The tabs of a plugin's details.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::plugins::ui::manager) enum Tab {
    Overview,
    Permissions,
    Contributions,
    Log,
}
