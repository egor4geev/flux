use crate::api::{ErrorReason::*, EventBatch, EventItem, EventKind::*, EventValue::*};
const PLUGINS: &[&str] = &[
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
pub(super) fn valid(batch: &EventBatch) -> bool {
    if !matches!(batch.schema_version, None | Some(1 | 2)) {
        return false;
    }
    if let Some(p) = &batch.system_profile {
        let major = &p.os_major;
        if p.os != batch.os
            || p.arch != batch.arch
            || (major != "unknown"
                && (!(1..=4).contains(&major.len()) || !major.bytes().all(|b| b.is_ascii_digit())))
        {
            return false;
        }
    }
    if let Some(e) = &batch.environment {
        let ids = &e.official_plugins;
        if ids.len() > 32
            || ids
                .iter()
                .enumerate()
                .any(|(i, id)| !PLUGINS.contains(&id.as_str()) || ids[..i].contains(id))
        {
            return false;
        }
    }
    batch.events.iter().all(valid_event)
}

fn valid_event(e: &EventItem) -> bool {
    if e.provider.is_some() && e.kind != CliError
        || e.adapter.is_some() && !matches!(e.kind, DebugLaunchHuman | DebugLaunchAgent)
    {
        return false;
    }
    if let Some(r) = e.reason {
        let expected = match r {
            Panic | UncaughtExit | WebviewCrash => Crash,
            _ => CliError,
        };
        if e.kind != expected {
            return false;
        }
    }
    match e.value {
        None => true,
        Some(
            DurationLess1m | Duration1To5m | Duration5To20m | Duration20To60m | Duration1To3h
            | DurationOver3h,
        ) => e.kind == SessionDurationBucket,
        Some(
            DurationLess300ms | Duration300To700ms | Startup700To1500ms | Startup1500To3000ms
            | DurationOver3s,
        ) => e.kind == StartupMsBucket,
        Some(
            PeakRamLess250mb | PeakRam250To500mb | PeakRam500mbTo1gb | PeakRam1To2gb
            | PeakRamOver2gb,
        ) => e.kind == PeakRamBucket,
        Some(_) => matches!(
            e.kind,
            RunLaunchHuman
                | RunLaunchAgent
                | TestRunHuman
                | TestRunAgent
                | DebugLaunchHuman
                | DebugLaunchAgent
        ),
    }
}

#[cfg(test)]
mod contract {
    use super::PLUGINS as IDS;
    use crate::api::*;
    include!("../../../../tests/fixtures/variants.rs");
}
