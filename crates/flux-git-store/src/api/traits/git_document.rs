use crate::GitStore;
use gpui::{Context, WeakEntity};
use std::path::Path;
use std::sync::Arc;

/// A registered document. A renamed file can receive an old read, so the store checks its path
/// again before applying the HEAD text. The reverse handle must not keep the store alive.
pub trait GitDocument: Sized + 'static {
    fn git_path(&self) -> Option<&Path>;
    fn attach_store(&mut self, store: WeakEntity<GitStore<Self>>);
    fn update_base(&mut self, base: Option<Arc<str>>, cx: &mut Context<Self>);
}
