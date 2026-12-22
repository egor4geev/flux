/// The tabs of a plugin's details.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Tab {
    Overview,
    Permissions,
    Contributions,
    Log,
}
