//! How many plugins the catalog has newer versions of, for those who have no store at hand.

use std::cell::RefCell;

use gpui::{App, Entity, WeakEntity};

use crate::PluginStore;
use crate::model::catalog::{peek, updates};

thread_local! {
    /// The store of the window whose Settings were drawn last: the installed plugins are the same in all.
    static STORE: RefCell<Option<WeakEntity<PluginStore>>> = const { RefCell::new(None) };
}

/// The installed plugins [`update_count`] compares with the catalog.
pub fn count_in(plugins: &Entity<PluginStore>) {
    STORE.with(|store| *store.borrow_mut() = Some(plugins.downgrade()));
}

/// How many installed plugins the catalog has a newer version of; none until the catalog is read.
pub fn update_count(cx: &App) -> usize {
    let store = STORE.with(|store| store.borrow().as_ref().and_then(WeakEntity::upgrade));
    match (store, peek(cx)) {
        (Some(store), Some(index)) => updates(store.read(cx), &index).len(),
        _ => 0,
    }
}
