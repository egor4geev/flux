//! An upstream (`origin/feature/x`) split into its remote and branch.

use flux_git::Remote;

/// `origin/feature/x` → (`origin`, `feature/x`), by the remotes that exist (a remote's name may
/// not contain `/`, but a branch's may).
pub(in crate::git) fn split_upstream(
    upstream: &str,
    remotes: &[Remote],
) -> Option<(String, String)> {
    remotes.iter().find_map(|remote| {
        let branch = upstream.strip_prefix(&remote.name)?.strip_prefix('/')?;
        Some((remote.name.clone(), branch.to_string()))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn remote(name: &str) -> Remote {
        Remote {
            name: name.into(),
            url: String::new(),
        }
    }

    #[test]
    fn upstreams_split_by_the_remotes_that_exist() {
        let remotes = vec![remote("origin"), remote("my-fork")];
        assert_eq!(
            split_upstream("origin/feature/x", &remotes),
            Some(("origin".into(), "feature/x".into()))
        );
        assert_eq!(
            split_upstream("my-fork/main", &remotes),
            Some(("my-fork".into(), "main".into()))
        );
        assert_eq!(split_upstream("gone/main", &remotes), None);
    }
}
