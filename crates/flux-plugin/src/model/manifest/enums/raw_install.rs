use serde::Deserialize;

/// `{ npm = […], bin = … }`, `{ github = …, asset = …, bin = … }`, `{ go = …, bin = … }`,
/// `{ rustup = …, fallback = {…} }`.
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
    Go {
        go: String,
        bin: String,
    },
    Rustup {
        rustup: String,
        fallback: Box<RawInstall>,
    },
}
