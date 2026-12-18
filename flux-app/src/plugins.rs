//! Plugins in a project window, from the catalog, installation and settings to the services and tools they provide.
//! The plugin store handles their calls and events, and the views, dialogs and conversations show their content.

pub(crate) mod bundled;
pub(crate) mod emoji;

pub(crate) mod calls;
pub(crate) mod catalog;
pub(crate) mod claude;
pub(crate) mod conversation;
pub(crate) mod dialog;
pub(crate) mod form;
pub(crate) mod gallery;
pub(crate) mod git;
pub(crate) mod images;
pub(crate) mod manager;
pub(crate) mod menus;
pub(crate) mod picker;
pub(crate) mod qr;
pub(crate) mod review;
pub(crate) mod services;
pub(crate) mod settings;
pub(crate) mod suggestions;
pub(crate) mod tasks;
pub(crate) mod terminals;
pub(crate) mod tools;
pub(crate) mod updates;
pub(crate) mod view;

pub(crate) mod store;

pub(crate) use store::*;
