//! The versions of the plugin API this Flux runs, and the interfaces a version's components
//! import.

/// The version of the plugin API a manifest names in `api`: what plugins are built for now (the
/// SDK, the template). API 0.4 added keys of the manifest only — a language's `injections` and
/// `file-patterns` — so its components are built with the 0.3 interfaces (`flux:plugin@0.3.0`,
/// [`wit_version`]); 0.5 (FluxGram) added the service, helpers, pictures, the conversation, tabs,
/// the file dialog and tools; 0.6 (the bot) — remote work, the computer's sleep and screen lock,
/// the actions at a session in the pult, tasks between plugins; 0.7 (multi-agent) — `agents`,
/// `agent.new-session` with agent choice, `agent-remote` with per-agent limits/region and context
/// usage, `[[agent-actions]]`, `{agent}` substitution in manifest titles, and `agent` record field;
/// 0.8 (automations) — `automation` (`[[triggers]]`, `emit`, `subscriptions`, `triggers-changed`,
/// `automations` remote control permission), `target-arg` / `foreign-text` on `[[tools]]`, and
/// service-role tool calls; 0.9 (chat automations) — `automation.emit-scoped` (open / bound /
/// private events), `automation.set-targets`, `tools.call-grants`, private approvals resolved by
/// the plugin they were delivered to, and `target-field` / `target-title` on `[[triggers]]`;
/// 0.10 (offline media & vision) — `media` (16 kHz PCM audio decode, video storyboard collages,
/// image resizing), `automation.emit-scoped-with-media`, `tools.respond-with-images`, and
/// `ui.conversation-transcript` / `conversation-transcript-clear`;
/// 0.11 — generated images for remote agent sessions (`agent-images`);
/// 0.12 (the plugins' windows in the look of the app) — `ui.set-styled-view`, large windows
/// (`location = "window"`), `agent.open-chats` / `add-to-draft` and `always-ask` on `[[tools]]`;
/// 0.13 (debugging) added keys of the manifest only — `[[debug-adapters]]`, `install` of whole
/// archives and of Python packages — so its components are built with the 0.12 interfaces.
pub const API_VERSION: &str = "0.13";

/// The versions this Flux runs, oldest first: a plugin built for an older one keeps working (its
/// calls are answered through `wit/v0.2` through `wit/v0.11`), and a plugin
/// without code (a language, a theme) names any of them.
pub const SUPPORTED_API_VERSIONS: &[&str] = &[
    "0.2",
    "0.3",
    "0.4",
    "0.5",
    "0.6",
    "0.7",
    "0.8",
    "0.9",
    "0.10",
    "0.11",
    "0.12",
    API_VERSION,
];

/// This Flux runs plugins built for `api`.
pub fn supports_api(api: &str) -> bool {
    SUPPORTED_API_VERSIONS.contains(&api)
}

/// The version of the interfaces (`wit/v…`) the component of a plugin built for `api` imports:
/// API 0.4 and 0.13 changed only the manifest, their components are built with the interfaces of the
/// version before.
pub fn wit_version(api: &str) -> &str {
    match api {
        "0.4" => "0.3",
        "0.13" => "0.12",
        other => other,
    }
}
