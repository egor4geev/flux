/// What the user looks for among the settings: the beginnings of the words typed, so that other endings
/// match too ("permissions" — "permission", «разрешения» — «разрешений»).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Query {
    /// Lowercase, "ё" as "е".
    pub(in crate::model::params) stems: Vec<Vec<char>>,
}
