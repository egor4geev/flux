use flux_update::Version;

use crate::app::model::updates::{Outcome, Phase, Status};
use crate::i18n::{tr, trf};

impl Status {
    /// An update on its way says more than the last check, and a check that runs more than the one before.
    pub(in crate::app) fn of(
        phase: &Phase,
        checking: bool,
        outcome: Option<&Outcome>,
        skipped: impl Fn(&Version) -> bool,
    ) -> Self {
        match phase {
            Phase::Downloading {
                version,
                done,
                total,
                ..
            } => {
                return Status::Downloading {
                    version: version.clone(),
                    percent: (done * 100).checked_div(*total).unwrap_or(0).min(100),
                };
            }
            Phase::Preparing { version } => return Status::Preparing(version.clone()),
            Phase::Ready(prepared) => return Status::Ready(prepared.version.clone()),
            Phase::Idle => {}
        }
        match outcome {
            _ if checking => Status::Checking,
            None => Status::Waiting,
            Some(Outcome::Latest) => Status::Latest,
            Some(Outcome::Failed(reason)) => Status::Failed(reason.clone()),
            Some(Outcome::Found(manifest)) => Status::Found {
                skipped: skipped(&manifest.version),
                version: manifest.version.clone(),
            },
        }
    }

    /// The line of the page.
    pub fn text(&self) -> String {
        match self {
            Status::Waiting => tr("Flux looks for a new version on its own").to_string(),
            Status::Checking => tr("Checking for updates…").to_string(),
            Status::Latest => tr("You have the latest version").to_string(),
            Status::Failed(reason) => trf("Couldn't check for updates: {0}", &[reason]),
            Status::Found {
                version,
                skipped: false,
            } => trf("Flux {0} is available", &[version]),
            Status::Found { version, .. } => trf("Flux {0} is available (skipped)", &[version]),
            Status::Downloading { version, percent } => {
                trf("Downloading Flux {0}… {1}%", &[version, percent])
            }
            Status::Preparing(version) => trf("Checking the download of Flux {0}…", &[version]),
            Status::Ready(version) => trf(
                "Flux {0} is ready: it installs when Flux restarts",
                &[version],
            ),
        }
    }

    /// Something goes on by itself: a new check would only get in its way.
    pub fn busy(&self) -> bool {
        matches!(
            self,
            Status::Checking | Status::Downloading { .. } | Status::Preparing(_) | Status::Ready(_)
        )
    }

    /// Worth a mark beside the page's name in the sidebar.
    pub fn calls(&self) -> bool {
        matches!(
            self,
            Status::Found { skipped: false, .. } | Status::Ready(_)
        )
    }
}

#[cfg(test)]
mod tests {
    use flux_update::{Channel, Manifest};

    use super::*;
    use crate::app::model::updates::implementations::scenario_phase::preview_phase;

    fn found() -> Outcome {
        Outcome::Found(Manifest {
            format: 1,
            version: Version::new(0, 11, 0),
            channel: Channel::Stable,
            date: String::new(),
            notes: String::new(),
            notes_url: None,
            platforms: Default::default(),
        })
    }

    #[test]
    fn the_last_check_is_told_in_its_words() {
        let status =
            |outcome: Option<&Outcome>| Status::of(&Phase::Idle, false, outcome, |_| false);
        assert_eq!(status(None), Status::Waiting);
        assert_eq!(status(Some(&Outcome::Latest)), Status::Latest);
        let failed = status(Some(&Outcome::Failed("no network".to_string())));
        assert_eq!(failed.text(), "Couldn't check for updates: no network");
        assert!(!failed.calls() && !failed.busy());
        let found = status(Some(&found()));
        assert_eq!(found.text(), "Flux 0.11.0 is available");
        assert!(found.calls() && !found.busy());
    }

    #[test]
    fn a_skipped_version_doesnt_call() {
        let status = Status::of(&Phase::Idle, false, Some(&found()), |version| {
            *version == Version::new(0, 11, 0)
        });
        assert_eq!(status.text(), "Flux 0.11.0 is available (skipped)");
        assert!(!status.calls());
    }

    #[test]
    fn what_goes_on_hides_the_last_check() {
        let checking = Status::of(&Phase::Idle, true, Some(&found()), |_| false);
        assert_eq!(checking, Status::Checking);
        let at = |phase: &str| {
            let phase = preview_phase(phase.to_string(), Version::new(0, 11, 0));
            Status::of(&phase, true, Some(&found()), |_| true)
        };
        let half = at("downloading:0.5");
        assert_eq!(half.text(), "Downloading Flux 0.11.0… 50%");
        assert!(half.busy() && !half.calls());
        assert_eq!(at("preparing"), Status::Preparing(Version::new(0, 11, 0)));
        let ready = at("ready");
        assert_eq!(
            ready.text(),
            "Flux 0.11.0 is ready: it installs when Flux restarts"
        );
        assert!(ready.busy() && ready.calls());
    }
}
