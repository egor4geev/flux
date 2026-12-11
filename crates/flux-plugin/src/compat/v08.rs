//! Plugins built for the API 0.8 (`wit/v0.8`): Flux runs them with the code of the current
//! version (0.9), as [`super::v07`] does for 0.7.
//!
//! 0.9 only added functions (`automation.emit-scoped`, `automation.set-targets`,
//! `tools.call-grants`) and types next to them, and no events: every interface of 0.8, `events`
//! included, is answered by the current implementations under the 0.8 names (`with`) — no
//! conversions. A 0.8 component simply doesn't import what 0.9 added.

use wasmtime::component::{HasSelf, Linker};

use crate::api::bindings::flux::plugin as current;
use crate::runtime::State;

/// The bindings of the API 0.8: the exports of a 0.8 component; every interface shares the 0.9
/// types directly via `with`.
pub(crate) mod bindings {
    wasmtime::component::bindgen!({
        path: "wit/v0.8",
        world: "plugin",
        with: {
            "flux:plugin/types@0.8.0": crate::api::bindings::flux::plugin::types,
            "flux:plugin/log@0.8.0": crate::api::bindings::flux::plugin::log,
            "flux:plugin/i18n@0.8.0": crate::api::i18n,
            "flux:plugin/commands@0.8.0": crate::api::bindings::flux::plugin::commands,
            "flux:plugin/notifications@0.8.0": crate::api::bindings::flux::plugin::notifications,
            "flux:plugin/dialogs@0.8.0": crate::api::bindings::flux::plugin::dialogs,
            "flux:plugin/editors@0.8.0": crate::api::bindings::flux::plugin::editors,
            "flux:plugin/project@0.8.0": crate::api::bindings::flux::plugin::project,
            "flux:plugin/storage@0.8.0": crate::api::bindings::flux::plugin::storage,
            "flux:plugin/settings@0.8.0": crate::api::bindings::flux::plugin::settings,
            "flux:plugin/status-bar@0.8.0": crate::api::bindings::flux::plugin::status_bar,
            "flux:plugin/ui@0.8.0": crate::api::bindings::flux::plugin::ui,
            "flux:plugin/http@0.8.0": crate::api::bindings::flux::plugin::http,
            "flux:plugin/server@0.8.0": crate::api::bindings::flux::plugin::server,
            "flux:plugin/process@0.8.0": crate::api::bindings::flux::plugin::process,
            "flux:plugin/terminal@0.8.0": crate::api::bindings::flux::plugin::terminal,
            "flux:plugin/review@0.8.0": crate::api::bindings::flux::plugin::review,
            "flux:plugin/git@0.8.0": crate::api::bindings::flux::plugin::git,
            "flux:plugin/diagnostics@0.8.0": crate::api::bindings::flux::plugin::diagnostics,
            "flux:plugin/secrets@0.8.0": crate::api::bindings::flux::plugin::secrets,
            "flux:plugin/timers@0.8.0": crate::api::bindings::flux::plugin::timers,
            "flux:plugin/system@0.8.0": crate::api::bindings::flux::plugin::system,
            "flux:plugin/picker@0.8.0": crate::api::bindings::flux::plugin::picker,
            "flux:plugin/links@0.8.0": crate::api::bindings::flux::plugin::links,
            "flux:plugin/agents@0.8.0": crate::api::bindings::flux::plugin::agents,
            "flux:plugin/agent@0.8.0": crate::api::bindings::flux::plugin::agent,
            "flux:plugin/contexts@0.8.0": crate::api::bindings::flux::plugin::contexts,
            "flux:plugin/service@0.8.0": crate::api::bindings::flux::plugin::service,
            "flux:plugin/tools@0.8.0": crate::api::bindings::flux::plugin::tools,
            "flux:plugin/agent-remote@0.8.0": crate::api::bindings::flux::plugin::agent_remote,
            "flux:plugin/tasks@0.8.0": crate::api::bindings::flux::plugin::tasks,
            "flux:plugin/automation@0.8.0": crate::api::bindings::flux::plugin::automation,
            "flux:plugin/events@0.8.0": crate::api::bindings::flux::plugin::events,
        },
    });
}

/// The version this module answers.
pub(crate) const API: &str = "0.8";

/// Adds the API 0.8 to the linker, next to the current version (0.9) and older ones.
pub(crate) fn add_to_linker(linker: &mut Linker<State>) -> wasmtime::Result<()> {
    macro_rules! unchanged {
        ($($interface:ident = $name:literal),* $(,)?) => {
            $(
                current::$interface::add_to_linker_instance::<State, HasSelf<State>>(
                    &mut linker.instance(concat!("flux:plugin/", $name, "@0.8.0"))?,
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
        agents = "agents",
        agent = "agent",
        contexts = "contexts",
        service = "service",
        tools = "tools",
        agent_remote = "agent-remote",
        tasks = "tasks",
        automation = "automation",
    );
    Ok(())
}
