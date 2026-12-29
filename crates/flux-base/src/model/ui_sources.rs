//! Source roots for the key binding and translation coverage tests.
pub(super) fn roots() -> Vec<std::path::PathBuf> {
    let here = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let repo = here.parent().unwrap().parent().unwrap();
    vec![
        here.join("src"),
        repo.join("crates/flux-terminal/src"),
        repo.join("crates/flux-git-store/src"),
        repo.join("crates/flux-media-ui/src"),
        repo.join("crates/flux-editor/src"),
        repo.join("crates/flux-git-ui/src"),
        repo.join("crates/flux-web/src"),
        repo.join("crates/flux-board/src"),
        repo.join("crates/flux-agents/src"),
        repo.join("crates/flux-plugins/src"),
        repo.join("crates/flux-flows/src"),
        repo.join("flux-app/src"),
    ]
}
