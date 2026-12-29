//! Closed allowlist of official Flux catalog plugin IDs (0% custom plugin names in telemetry).

const OFFICIAL_PLUGIN_IDS: &[&str] = &[
    "flux.angular",
    "flux.astro",
    "flux.css",
    "flux.darcula",
    "flux.dockerfile",
    "flux.dotenv",
    "flux.eslint",
    "flux.fluxgram",
    "flux.go",
    "flux.html",
    "flux.icons-tiles",
    "flux.ignore",
    "flux.ini",
    "flux.json",
    "flux.makefile",
    "flux.markdown",
    "flux.notes",
    "flux.python",
    "flux.remote",
    "flux.rust",
    "flux.shell",
    "flux.solarized",
    "flux.sql",
    "flux.svelte",
    "flux.tailwind",
    "flux.todo",
    "flux.toml",
    "flux.vue",
    "flux.yaml",
    "flux.yandex",
];

/// Returns true only for plugin IDs in the official Flux catalog allowlist.
pub fn is_official_plugin_id(id: &str) -> bool {
    OFFICIAL_PLUGIN_IDS.contains(&id)
}
