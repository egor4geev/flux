use crate::api::InstallSpec;
use crate::model::manifest::RawInstall;

impl RawInstall {
    /// One of the recipes API 0.13 has added.
    pub(in crate::model::manifest) fn is_whole(&self) -> bool {
        match self {
            RawInstall::GitHubArchive { .. } | RawInstall::PyPi { .. } => true,
            RawInstall::Rustup { fallback, .. } => fallback.is_whole(),
            RawInstall::Npm { .. } | RawInstall::GitHub { .. } | RawInstall::Go { .. } => false,
        }
    }

    pub(in crate::model::manifest) fn check(self) -> InstallSpec {
        match self {
            RawInstall::Npm { npm, bin } => InstallSpec::Npm { packages: npm, bin },
            RawInstall::GitHub { github, asset, bin } => InstallSpec::GitHub {
                repo: github,
                asset,
                bin,
            },
            RawInstall::GitHubArchive {
                github,
                assets,
                entry,
            } => InstallSpec::GitHubArchive {
                repo: github,
                assets,
                entry,
            },
            RawInstall::PyPi { pypi, entry } => InstallSpec::PyPi {
                package: pypi,
                entry,
            },
            RawInstall::Go { go, bin } => InstallSpec::Go { package: go, bin },
            RawInstall::Rustup { rustup, fallback } => InstallSpec::Rustup {
                component: rustup,
                fallback: Box::new(fallback.check()),
            },
        }
    }
}
