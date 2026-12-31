/// Where downloads come from; tests point them at local files.
pub(in crate::services::install) struct Sources {
    pub(in crate::services::install) github_api: String,
    pub(in crate::services::install) github: String,
    pub(in crate::services::install) node_dist: String,
    pub(in crate::services::install) pypi: String,
}
