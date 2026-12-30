//! Debugging in the window: the project's breakpoints come with its state and go with its files.

use std::path::{Path, PathBuf};

use gpui::Context;
use gpui::prelude::*;

use super::Workspace;
use super::structs::debug_tool::DebugTool;
use crate::debug::Debugger;
use crate::debug::api::{DebuggerEvent, SavedDebug};

impl Workspace {
    pub(super) fn build_debug(cx: &mut Context<Self>) -> DebugTool {
        let debugger = cx.new(|_| Debugger::default());
        cx.subscribe(&debugger, |this, _, event, cx| match event {
            DebuggerEvent::BreakpointsChanged => this.schedule_state_save(cx),
        })
        .detach();
        DebugTool { debugger }
    }

    /// What the project of the window kept; nothing — it is new here.
    pub(super) fn restore_debug(&mut self, saved: SavedDebug, cx: &mut Context<Self>) {
        self.debug
            .debugger
            .update(cx, |debugger, cx| debugger.restore(saved, cx));
    }

    /// A file or a folder has another name: its breakpoints stay with it.
    pub(super) fn breakpoints_moved(&mut self, from: &Path, to: &Path, cx: &mut Context<Self>) {
        self.debug.debugger.update(cx, |debugger, cx| {
            debugger.change_breakpoints(|breakpoints| breakpoints.renamed(from, to), cx)
        });
    }

    pub(super) fn breakpoints_deleted(&mut self, paths: &[PathBuf], cx: &mut Context<Self>) {
        self.debug.debugger.update(cx, |debugger, cx| {
            debugger.change_breakpoints(|breakpoints| breakpoints.deleted(paths), cx)
        });
    }
}
