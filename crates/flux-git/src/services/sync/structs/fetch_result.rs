/// What a fetch brought.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FetchResult {
    /// Remote branches that got new commits, and how many ("origin/main", 3).
    pub updated: Vec<(String, u32)>,
    /// Remote branches that appeared.
    pub new_branches: Vec<String>,
    /// Remote branches that are gone (pruned).
    pub pruned: Vec<String>,
}
