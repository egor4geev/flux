use wasmtime::Store;

use crate::api::events::Event;
use crate::api::types::CommandContext;
use crate::services::runtime::{Exports, State};

impl Exports {
    pub(in crate::services::runtime) fn activate(
        &self,
        store: &mut Store<State>,
    ) -> wasmtime::Result<()> {
        match self {
            Exports::Current(plugin) => plugin.call_activate(store),
            Exports::V0_2(plugin) => plugin.call_activate(store),
            Exports::V0_3(plugin) => plugin.call_activate(store),
            Exports::V0_5(plugin) => plugin.call_activate(store),
            Exports::V0_6(plugin) => plugin.call_activate(store),
            Exports::V0_7(plugin) => plugin.call_activate(store),
            Exports::V0_8(plugin) => plugin.call_activate(store),
            Exports::V0_9(plugin) => plugin.call_activate(store),
            Exports::V0_10(plugin) => plugin.call_activate(store),
            Exports::V0_11(plugin) => plugin.call_activate(store),
        }
    }

    pub(in crate::services::runtime) fn deactivate(
        &self,
        store: &mut Store<State>,
    ) -> wasmtime::Result<()> {
        match self {
            Exports::Current(plugin) => plugin.call_deactivate(store),
            Exports::V0_2(plugin) => plugin.call_deactivate(store),
            Exports::V0_3(plugin) => plugin.call_deactivate(store),
            Exports::V0_5(plugin) => plugin.call_deactivate(store),
            Exports::V0_6(plugin) => plugin.call_deactivate(store),
            Exports::V0_7(plugin) => plugin.call_deactivate(store),
            Exports::V0_8(plugin) => plugin.call_deactivate(store),
            Exports::V0_9(plugin) => plugin.call_deactivate(store),
            Exports::V0_10(plugin) => plugin.call_deactivate(store),
            Exports::V0_11(plugin) => plugin.call_deactivate(store),
        }
    }

    pub(in crate::services::runtime) fn run_command(
        &self,
        store: &mut Store<State>,
        command: &str,
        context: &CommandContext,
    ) -> wasmtime::Result<()> {
        match self {
            Exports::Current(plugin) => plugin.call_run_command(store, command, context),
            Exports::V0_2(plugin) => {
                plugin.call_run_command(store, command, &crate::compat::command_context(context))
            }
            Exports::V0_3(plugin) => plugin.call_run_command(
                store,
                command,
                &crate::compat::v03::command_context(context),
            ),
            // 0.6 through 0.12 kept 0.5's context: the same type.
            Exports::V0_5(plugin) => plugin.call_run_command(store, command, context),
            Exports::V0_6(plugin) => plugin.call_run_command(store, command, context),
            Exports::V0_7(plugin) => plugin.call_run_command(store, command, context),
            Exports::V0_8(plugin) => plugin.call_run_command(store, command, context),
            Exports::V0_9(plugin) => plugin.call_run_command(store, command, context),
            Exports::V0_10(plugin) => plugin.call_run_command(store, command, context),
            Exports::V0_11(plugin) => plugin.call_run_command(store, command, context),
        }
    }

    pub(in crate::services::runtime) fn on_event(
        &self,
        store: &mut Store<State>,
        event: &Event,
    ) -> wasmtime::Result<()> {
        match self {
            Exports::Current(plugin) => plugin.call_on_event(store, event),
            Exports::V0_2(plugin) => match crate::compat::event(event) {
                Some(event) => plugin.call_on_event(store, &event),
                // A 0.3+ event: the plugin can't have asked for it.
                None => Ok(()),
            },
            Exports::V0_3(plugin) => match crate::compat::v03::event(event) {
                Some(event) => plugin.call_on_event(store, &event),
                // A 0.5+ event: the plugin can't have asked for it.
                None => Ok(()),
            },
            Exports::V0_5(plugin) => match crate::compat::v05::event(event) {
                Some(event) => plugin.call_on_event(store, &event),
                // A 0.6+ event: the plugin can't have asked for it.
                None => Ok(()),
            },
            Exports::V0_6(plugin) => match crate::compat::v06::event(event) {
                Some(event) => plugin.call_on_event(store, &event),
                // A 0.7+ event: a 0.6 plugin doesn't know it.
                None => Ok(()),
            },
            Exports::V0_7(plugin) => match crate::compat::v07::event(event) {
                Some(event) => plugin.call_on_event(store, &event),
                // A 0.8 automation event: a 0.7 plugin doesn't know it.
                None => Ok(()),
            },
            Exports::V0_8(plugin) => match crate::compat::v010::event(event) {
                Some(event) => plugin.call_on_event(store, &event),
                None => Ok(()),
            },
            Exports::V0_9(plugin) => match crate::compat::v010::event(event) {
                Some(event) => plugin.call_on_event(store, &event),
                None => Ok(()),
            },
            Exports::V0_10(plugin) => match crate::compat::v010::event(event) {
                Some(event) => plugin.call_on_event(store, &event),
                None => Ok(()),
            },
            // 0.12 kept 0.11's events: the same type.
            Exports::V0_11(plugin) => plugin.call_on_event(store, event),
        }
    }
}
