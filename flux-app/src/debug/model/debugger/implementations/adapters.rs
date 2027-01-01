//! The debuggers the project can have: read off the UI thread and kept at hand, because a button asks
//! for them whenever it is drawn.

use std::path::{Path, PathBuf};

use flux_dap::{AdapterRegistry, DEBUG_CONFIG_REL_PATH, DebugAdapter, DebugError, adapter_for};
use flux_run::RunConfig;
use gpui::prelude::*;
use gpui::{App, Context, Task};

use crate::base::contributions;
use crate::debug::model::debugger::{Adapters, Debugger};

impl Adapters {
    /// All there are now, and why the project's own can't be read.
    pub(in crate::debug::model::debugger) fn read(
        &self,
        cx: &App,
    ) -> Task<(AdapterRegistry, Option<String>)> {
        let root = self.root.clone();
        let plugins = contributions::debug_adapters(cx);
        cx.background_spawn(async move {
            let known = AdapterRegistry::default().with(plugins);
            let Some(root) = root else {
                return (known, None);
            };
            match known.clone().with_project(&root) {
                Ok(all) => (all, None),
                Err(DebugError::Settings(error)) => (known, Some(error)),
                Err(error) => (known, Some(format!("{error:?}"))),
            }
        })
    }
}

impl Debugger {
    /// Another project in the window: its debuggers, and what was debugged in the old one ends.
    pub(crate) fn set_root(&mut self, root: Option<PathBuf>, cx: &mut Context<Self>) {
        self.close(cx);
        self.adapters.root = root;
        self.look_for_adapters(cx);
    }

    /// The project, the plugins or the project's file with debuggers have changed.
    pub(crate) fn look_for_adapters(&mut self, cx: &mut Context<Self>) {
        let reading = self.adapters.read(cx);
        self.adapters.reading = Some(cx.spawn(async move |this, cx| {
            let (known, error) = reading.await;
            this.update(cx, |this, cx| this.adapters_read(known, error, cx))
                .ok();
        }));
    }

    pub(in crate::debug::model::debugger) fn adapters_read(
        &mut self,
        known: AdapterRegistry,
        error: Option<String>,
        cx: &mut Context<Self>,
    ) {
        if self.adapters.known != known || self.adapters.error != error {
            self.adapters.known = known;
            self.adapters.error = error;
            cx.notify();
        }
    }

    /// Whether what changed on the disk is the project's file with debuggers; `None` — anything may
    /// have changed.
    pub(crate) fn changes_adapters(&self, paths: Option<&[PathBuf]>) -> bool {
        let Some(root) = &self.adapters.root else {
            return false;
        };
        let file = root.join(DEBUG_CONFIG_REL_PATH);
        let folder = file.parent().unwrap_or(root);
        paths.is_none_or(|paths| {
            let mut paths = paths.iter();
            paths.any(|path| *path == file || path == folder)
        })
    }

    /// The debugger of `config`; none — there is nothing to debug in it.
    pub(crate) fn adapter_for(&self, config: &RunConfig) -> Option<&DebugAdapter> {
        adapter_for(&self.adapters.known, config)
    }

    /// There is a debugger for the file.
    pub(crate) fn knows(&self, path: &Path) -> bool {
        self.adapters.known.for_file(path).is_some()
    }

    /// Why the project's own debuggers can't be read.
    pub(crate) fn adapters_error(&self) -> Option<&str> {
        self.adapters.error.as_deref()
    }
}
