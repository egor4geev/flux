//! The linker's interfaces under the API 0.6 names.

use wasmtime::component::{HasSelf, Linker};

use crate::api::bindings::flux::plugin as current;
use crate::model::compat::v06::bindings::flux::plugin as v6;
use crate::runtime::State;

/// The version this module answers.
pub(crate) const API: &str = "0.6";

/// Adds the API 0.6 to the linker, next to the current version and the older ones.
pub(crate) fn add_to_linker(linker: &mut Linker<State>) -> wasmtime::Result<()> {
    macro_rules! unchanged {
        ($($interface:ident = $name:literal),* $(,)?) => {
            $(
                current::$interface::add_to_linker_instance::<State, HasSelf<State>>(
                    &mut linker.instance(concat!("flux:plugin/", $name, "@0.6.0"))?,
                    |state| state,
                )?;
            )*
        };
    }
    unchanged!(
        log = "log",
        i18n = "i18n",
        commands = "commands",
        notifications = "notifications",
        dialogs = "dialogs",
        editors = "editors",
        project = "project",
        storage = "storage",
        settings = "settings",
        status_bar = "status-bar",
        ui = "ui",
        http = "http",
        server = "server",
        process = "process",
        terminal = "terminal",
        review = "review",
        git = "git",
        diagnostics = "diagnostics",
        secrets = "secrets",
        timers = "timers",
        system = "system",
        picker = "picker",
        links = "links",
        contexts = "contexts",
        service = "service",
        tools = "tools",
    );
    v6::claude::add_to_linker::<State, HasSelf<State>>(linker, |state| state)?;
    v6::claude_remote::add_to_linker::<State, HasSelf<State>>(linker, |state| state)?;
    v6::tasks::add_to_linker::<State, HasSelf<State>>(linker, |state| state)
}
