use crate::services::install::Sources;

impl Default for Sources {
    fn default() -> Self {
        Self {
            github_api: "https://api.github.com".into(),
            github: "https://github.com".into(),
            node_dist: "https://nodejs.org/dist".into(),
            pypi: "https://pypi.org/pypi".into(),
        }
    }
}
