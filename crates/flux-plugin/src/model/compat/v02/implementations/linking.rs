//! The linker's interfaces under the API 0.2 names.

use wasmtime::component::{HasSelf, Linker};

use crate::api::bindings::flux::plugin as current;
use crate::model::compat::v02::bindings::flux::plugin as v2;
use crate::model::compat::{v03, v05, v06, v07, v08, v09, v010, v011};
use crate::runtime::State;

/// The version this module answers.
pub(crate) const API: &str = "0.2";

/// Adds the API 0.2 to the linker, next to the current version (the names differ by their
/// version: `flux:plugin/log@0.2.0`).
pub(crate) fn add_to_linker(linker: &mut Linker<State>) -> wasmtime::Result<()> {
    // The interfaces whose functions 0.3 didn't change: the current implementations under the
    // 0.2 names. `types` and `events` hold types only: their imports need no definition.
    macro_rules! unchanged {
        ($($interface:ident = $name:literal),* $(,)?) => {
            $(
                current::$interface::add_to_linker_instance::<State, HasSelf<State>>(
                    &mut linker.instance(concat!("flux:plugin/", $name, "@0.2.0"))?,
                    |state| state,
                )?;
            )*
        };
    }
    unchanged!(
        log = "log",
        i18n = "i18n",
        commands = "commands",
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
    );
    v2::notifications::add_to_linker::<State, HasSelf<State>>(linker, |state| state)?;
    v2::ui::add_to_linker::<State, HasSelf<State>>(linker, |state| state)?;
    v03::add_to_linker(linker)?;
    v05::add_to_linker(linker)?;
    v06::add_to_linker(linker)?;
    v07::add_to_linker(linker)?;
    v08::add_to_linker(linker)?;
    v09::add_to_linker(linker)?;
    v010::add_to_linker(linker)?;
    v011::add_to_linker(linker)
}
