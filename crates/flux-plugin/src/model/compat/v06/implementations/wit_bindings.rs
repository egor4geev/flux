//! The WIT bindings of the API 0.6, generated (`bindgen!`).

/// The bindings of the API 0.6: the exports of a 0.6 component, plus `claude`, `claude-remote`,
/// `tasks`, and `events`; everything else shares the 0.7 types directly via `with`.
pub(crate) mod bindings {
    wasmtime::component::bindgen!({
        path: "wit/v0.6",
        world: "plugin",
        with: {
            "flux:plugin/types@0.6.0": crate::api::bindings::flux::plugin::types,
            "flux:plugin/log@0.6.0": crate::api::bindings::flux::plugin::log,
            "flux:plugin/i18n@0.6.0": crate::api::i18n,
            "flux:plugin/commands@0.6.0": crate::api::bindings::flux::plugin::commands,
            "flux:plugin/notifications@0.6.0": crate::api::bindings::flux::plugin::notifications,
            "flux:plugin/dialogs@0.6.0": crate::api::bindings::flux::plugin::dialogs,
            "flux:plugin/editors@0.6.0": crate::api::bindings::flux::plugin::editors,
            "flux:plugin/project@0.6.0": crate::api::bindings::flux::plugin::project,
            "flux:plugin/storage@0.6.0": crate::api::bindings::flux::plugin::storage,
            "flux:plugin/settings@0.6.0": crate::api::bindings::flux::plugin::settings,
            "flux:plugin/status-bar@0.6.0": crate::api::bindings::flux::plugin::status_bar,
            "flux:plugin/ui@0.6.0": crate::api::bindings::flux::plugin::ui,
            "flux:plugin/http@0.6.0": crate::api::bindings::flux::plugin::http,
            "flux:plugin/server@0.6.0": crate::api::bindings::flux::plugin::server,
            "flux:plugin/process@0.6.0": crate::api::bindings::flux::plugin::process,
            "flux:plugin/terminal@0.6.0": crate::api::bindings::flux::plugin::terminal,
            "flux:plugin/review@0.6.0": crate::api::bindings::flux::plugin::review,
            "flux:plugin/git@0.6.0": crate::api::bindings::flux::plugin::git,
            "flux:plugin/diagnostics@0.6.0": crate::api::bindings::flux::plugin::diagnostics,
            "flux:plugin/secrets@0.6.0": crate::api::bindings::flux::plugin::secrets,
            "flux:plugin/timers@0.6.0": crate::api::bindings::flux::plugin::timers,
            "flux:plugin/system@0.6.0": crate::api::bindings::flux::plugin::system,
            "flux:plugin/picker@0.6.0": crate::api::bindings::flux::plugin::picker,
            "flux:plugin/links@0.6.0": crate::api::bindings::flux::plugin::links,
            "flux:plugin/contexts@0.6.0": crate::api::bindings::flux::plugin::contexts,
            "flux:plugin/service@0.6.0": crate::api::bindings::flux::plugin::service,
            "flux:plugin/tools@0.6.0": crate::api::bindings::flux::plugin::tools,
        },
    });
}
