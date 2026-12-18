use flux_git::Stash;

/// The stashes of one repository, for [`build_rows`].
///
/// [`build_rows`]: crate::git::stash_panel::build_rows
pub(crate) struct RepoStashes<'a> {
    pub repo: usize,
    pub name: String,
    pub stashes: &'a [Stash],
}
