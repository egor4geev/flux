use std::time::Duration;

use gpui::AsyncApp;

use crate::app::services::scenario::STEP_PAUSE;

/// `memory-report:<path>`: the report built as the UI builds it, written in the background.
pub(in crate::app::services::scenario) fn memory_report_step(
    path: &str,
    cx: &mut AsyncApp,
) -> Duration {
    let path = std::path::PathBuf::from(path);
    let started = std::time::Instant::now();
    let Ok(report) = cx.update(crate::app::memory_report::report) else {
        println!("MEMORY-REPORT {} no app", path.display());
        return STEP_PAUSE;
    };
    cx.background_executor()
        .spawn(async move {
            let report = report.await;
            let mut written = std::fs::write(&path, report.to_text()).is_ok();
            #[cfg(target_os = "macos")]
            {
                let regions: Vec<String> = flux_platform::memory::regions_by_tag()
                    .iter()
                    .map(|total| {
                        format!(
                            "tag {:3} share {} external {} cache {} libs {} volatile {} \
                             regions {:5} dirty {:10} swapped {:10}",
                            total.tag,
                            total.share_mode,
                            u8::from(total.external),
                            u8::from(total.shared_cache),
                            u8::from(total.shared_region),
                            u8::from(total.reclaimable),
                            total.regions,
                            total.dirty,
                            total.swapped
                        )
                    })
                    .collect();
                let mut regions_path = path.clone().into_os_string();
                regions_path.push(".regions");
                written &= std::fs::write(regions_path, regions.join("\n")).is_ok();
            }
            println!(
                "MEMORY-REPORT {} {} ms{}",
                path.display(),
                started.elapsed().as_millis(),
                if written { "" } else { " (not written)" }
            );
        })
        .detach();
    STEP_PAUSE
}
