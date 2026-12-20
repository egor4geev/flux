use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use flux_update::Version;
use flux_update::install::Prepared;

use crate::app::model::updates::Phase;

/// Builds the requested preview before the scenario opens its first window.
pub(in crate::app) fn preview_phase(phase: String, version: Version) -> Phase {
    let (name, fraction) = phase.split_once(':').unwrap_or((phase.as_str(), "0"));
    match name {
        "downloading" => {
            let total = 31_457_280;
            let fraction: f64 = fraction.parse().unwrap_or(0.);
            Phase::Downloading {
                version,
                done: (total as f64 * fraction) as u64,
                total,
                cancel: Arc::new(AtomicBool::new(false)),
            }
        }
        "preparing" => Phase::Preparing { version },
        "ready" => Phase::Ready(Prepared {
            app: PathBuf::from("/tmp/Flux.app"),
            target: PathBuf::from("/Applications/Flux.app"),
            version,
        }),
        _ => Phase::Idle,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn download_preview_uses_the_fraction_of_the_archive() {
        let version = Version::new(0, 2, 0);
        let phase = preview_phase("downloading:0.5".into(), version.clone());
        assert!(matches!(
            phase,
            Phase::Downloading {
                done: 15_728_640,
                total: 31_457_280,
                ..
            }
        ));
        assert!(matches!(
            preview_phase("unknown".into(), version),
            Phase::Idle
        ));
    }
}
