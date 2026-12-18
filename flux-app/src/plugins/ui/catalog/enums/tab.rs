/// The tabs of a plugin's details in the Marketplace.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::plugins::ui::catalog) enum Tab {
    Overview,
    Permissions,
    Contributions,
}
