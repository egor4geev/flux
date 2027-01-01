use std::collections::BTreeMap;

use serde::Deserialize;

/// `{ npm = […], bin = … }`, `{ github = …, asset = …, bin = … }`, `{ go = …, bin = … }`,
/// `{ rustup = …, fallback = {…} }`; since API 0.13 `{ github = …, assets = {…}, entry = … }` and
/// `{ pypi = …, entry = … }`.
#[derive(Deserialize)]
#[serde(untagged)]
pub(in crate::model::manifest) enum RawInstall {
    Npm {
        npm: Vec<String>,
        bin: String,
    },
    GitHub {
        github: String,
        asset: String,
        bin: String,
    },
    GitHubArchive {
        github: String,
        assets: BTreeMap<String, String>,
        entry: String,
    },
    PyPi {
        pypi: String,
        entry: String,
    },
    Go {
        go: String,
        bin: String,
    },
    Rustup {
        rustup: String,
        fallback: Box<RawInstall>,
    },
}
