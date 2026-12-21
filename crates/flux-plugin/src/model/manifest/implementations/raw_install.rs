use crate::api::InstallSpec;
use crate::model::manifest::RawInstall;

impl RawInstall {
    pub(in crate::model::manifest) fn check(self) -> InstallSpec {
        match self {
            RawInstall::Npm { npm, bin } => InstallSpec::Npm { packages: npm, bin },
            RawInstall::GitHub { github, asset, bin } => InstallSpec::GitHub {
                repo: github,
                asset,
                bin,
            },
            RawInstall::Go { go, bin } => InstallSpec::Go { package: go, bin },
            RawInstall::Rustup { rustup, fallback } => InstallSpec::Rustup {
                component: rustup,
                fallback: Box::new(fallback.check()),
            },
        }
    }
}
