//! The linker's interfaces under the API 0.3 names.

use wasmtime::component::{HasSelf, Linker};

use crate::api::bindings::flux::plugin as current;
use crate::model::compat::v03::bindings::flux::plugin as v3;
use crate::runtime::State;

/// The version of the interfaces this module answers (API 0.3 and 0.4).
pub(crate) const API: &str = "0.3";

/// Adds the API 0.3 to the linker, next to the current version and 0.2 (the names differ by their
/// version: `flux:plugin/log@0.3.0`).
pub(crate) fn add_to_linker(linker: &mut Linker<State>) -> wasmtime::Result<()> {
    // The interfaces whose functions 0.5 didn't change (or only added to): the current
    // implementations under the 0.3 names. `types` and `events` hold types only.
    macro_rules! unchanged {
        ($($interface:ident = $name:literal),* $(,)?) => {
            $(
                current::$interface::add_to_linker_instance::<State, HasSelf<State>>(
                    &mut linker.instance(concat!("flux:plugin/", $name, "@0.3.0"))?,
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
        links = "links",
        contexts = "contexts",
    );
    v3::ui::add_to_linker::<State, HasSelf<State>>(linker, |state| state)?;
    v3::picker::add_to_linker::<State, HasSelf<State>>(linker, |state| state)?;
    v3::claude::add_to_linker::<State, HasSelf<State>>(linker, |state| state)?;
    Ok(())
}
