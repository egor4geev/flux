use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use flux_update::install::{self, Prepared};
use flux_update::{CheckError, Release, Version};
use futures::StreamExt;
use futures::channel::mpsc;
use gpui::{AppContext as _, Context};

#[cfg(feature = "scenario")]
use crate::app::services::updates::scenario_phase;
use crate::app::services::updates::{
    CheckForUpdates, InstallUpdate, Mode, OpenReleasePage, Outcome, Phase, RestartToUpdate,
    STARTUP_DELAY, State, Step, Updates, WAKE, automatic, available_card, describe, dismiss_cards,
    due, explain_cannot_install, now, offer, open_notes,
};
use crate::base::notification_center::NotificationGroup;
use crate::base::notifications::Notification;
use crate::base::settings;
use crate::i18n::{tr, trf};

impl Updates {
    pub(in crate::app::services::updates) fn new(cx: &mut Context<Self>) -> Self {
        let checks = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(STARTUP_DELAY).await;
            let mut launch = true;
            loop {
                let launched = std::mem::take(&mut launch);
                let Ok(wait) = this.update(cx, |this, cx| this.tick(launched, cx)) else {
                    return;
                };
                cx.background_executor().timer(wait).await;
            }
        });
        #[allow(unused_mut)]
        let mut updates = Self {
            checking: false,
            mode: Mode::Auto,
            outcome: None,
            release: None,
            phase: Phase::Idle,
            download: 0,
            state: State::load(),
            notified: None,
            restart_requested: false,
            _loop: checks,
        };
        #[cfg(feature = "scenario")]
        scenario_phase(&mut updates);
        updates
    }

    pub fn checking(&self) -> bool {
        self.checking
    }

    pub fn outcome(&self) -> Option<&Outcome> {
        self.outcome.as_ref()
    }

    pub fn phase(&self) -> &Phase {
        &self.phase
    }

    /// When Flux last asked for a new version (Unix seconds).
    pub fn last_check(&self) -> Option<u64> {
        self.state.last_check
    }

    /// The automatic check, when it is due: returns how long to sleep till the next look. The first
    /// look after a launch checks right away (see [`due`]).
    fn tick(&mut self, launch: bool, cx: &mut Context<Self>) -> Duration {
        if !automatic(cx) {
            return WAKE;
        }
        let now = now();
        let due = due(self.state.last_check, launch);
        if now < due {
            return Duration::from_secs(due - now).min(WAKE);
        }
        if !self.checking && matches!(self.phase, Phase::Idle) {
            self.check(Mode::Auto, cx);
        }
        WAKE
    }

    /// Asks GitHub for the newest release of the channel (off the UI thread).
    pub(in crate::app::services::updates) fn check(&mut self, mode: Mode, cx: &mut Context<Self>) {
        if self.checking {
            self.mode = self.mode.max(mode);
            return;
        }
        // An update downloaded or on its way: asking again would only offer it again.
        if mode == Mode::Manual && !matches!(self.phase, Phase::Idle) {
            if let Some(manifest) = self.release.clone() {
                open_notes(manifest, cx);
            }
            return;
        }
        self.checking = true;
        self.mode = mode;
        cx.notify();
        let channel = settings::updates(cx).channel;
        let task = cx.background_spawn(async move { flux_update::latest(channel) });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            this.update(cx, |this, cx| this.checked(result, cx)).ok();
        })
        .detach();
    }

    fn checked(&mut self, result: Result<Release, CheckError>, cx: &mut Context<Self>) {
        self.checking = false;
        let mode = self.mode;
        self.state.last_check = Some(now());
        self.state.save();
        match result {
            Ok(release) if release.is_update => {
                let manifest = release.manifest;
                self.outcome = Some(Outcome::Found(manifest.clone()));
                self.release = Some(manifest.clone());
                match mode {
                    Mode::Manual => open_notes(manifest.clone(), cx),
                    Mode::Inline => {}
                    Mode::Auto => {
                        let version = manifest.version.to_string();
                        let skipped = self.state.skipped.as_deref() == Some(version.as_str());
                        if !skipped && self.notified.as_ref() != Some(&manifest.version) {
                            self.notified = Some(manifest.version.clone());
                            offer(available_card(&manifest), cx);
                        }
                    }
                }
            }
            Ok(_) => {
                self.outcome = Some(Outcome::Latest);
                if matches!(self.phase, Phase::Idle) {
                    self.release = None;
                }
                if mode == Mode::Manual {
                    offer(
                        Notification::success(trf(
                            "Flux {0} is up to date",
                            &[&flux_update::current_version()],
                        ))
                        .group(NotificationGroup::Updates)
                        .transient(),
                        cx,
                    );
                }
            }
            Err(error) => {
                log::warn!("updates: {error}");
                let reason = describe(&error);
                self.outcome = Some(Outcome::Failed(reason.clone()));
                if mode == Mode::Manual {
                    offer(
                        Notification::warning(tr("Couldn't check for updates"))
                            .body(reason)
                            .action(tr("Retry"), CheckForUpdates)
                            .group(NotificationGroup::Updates),
                        cx,
                    );
                }
            }
        }
        cx.notify();
    }

    /// The channel changed: what was found for the other one no longer applies; the page asks
    /// again.
    pub fn channel_changed(&mut self, cx: &mut Context<Self>) {
        if matches!(self.phase, Phase::Idle) {
            self.release = None;
            self.outcome = None;
            dismiss_cards(cx);
        }
        self.check(Mode::Inline, cx);
    }

    /// Check Now on Settings → Updates.
    pub fn check_now(&mut self, cx: &mut Context<Self>) {
        self.check(Mode::Inline, cx);
    }

    /// Update and Restart: download, check, then quit to install.
    pub(in crate::app::services::updates) fn install(
        &mut self,
        window: Option<gpui::AnyWindowHandle>,
        cx: &mut Context<Self>,
    ) {
        let Some(manifest) = self.release.clone() else {
            return;
        };
        match &self.phase {
            Phase::Ready(prepared) if prepared.version == manifest.version => {
                return self.restart(cx);
            }
            Phase::Idle => {}
            // Already on its way.
            _ => return,
        }
        if let Err(reason) = install::can_install() {
            explain_cannot_install(reason, manifest, window, cx);
            return;
        }
        dismiss_cards(cx);
        self.download += 1;
        let generation = self.download;
        let cancel = Arc::new(AtomicBool::new(false));
        let total = manifest.platform().map_or(0, |platform| platform.size);
        self.phase = Phase::Downloading {
            version: manifest.version.clone(),
            done: 0,
            total,
            cancel: cancel.clone(),
        };
        cx.notify();

        let (sender, mut steps) = mpsc::unbounded::<Step>();
        let work = cx.background_spawn({
            let manifest = manifest.clone();
            async move {
                // Every per cent, not every chunk: each step redraws the windows.
                let mut shown = None;
                let archive =
                    flux_update::download::download(&manifest, &cancel, &mut |done, total| {
                        let percent = (done * 100).checked_div(total);
                        if percent != shown || done == total {
                            shown = percent;
                            sender.unbounded_send(Step::Progress(done, total)).ok();
                        }
                    })?;
                if cancel.load(Ordering::Relaxed) {
                    return Err(flux_update::download::CANCELLED.to_string());
                }
                sender.unbounded_send(Step::Preparing).ok();
                install::prepare(&archive, &manifest.version)
            }
        });
        cx.spawn(async move |this, cx| {
            while let Some(step) = steps.next().await {
                let alive = this.update(cx, |this, cx| {
                    if this.download == generation {
                        this.step(step, cx);
                    }
                });
                if alive.is_err() {
                    return;
                }
            }
        })
        .detach();
        cx.spawn(async move |this, cx| {
            let result = work.await;
            this.update(cx, |this, cx| {
                if this.download == generation {
                    this.downloaded(result, cx);
                }
            })
            .ok();
        })
        .detach();
    }

    fn step(&mut self, step: Step, cx: &mut Context<Self>) {
        match (&mut self.phase, step) {
            (Phase::Downloading { done, total, .. }, Step::Progress(now, all)) => {
                *done = now;
                *total = all;
            }
            (Phase::Downloading { version, .. }, Step::Preparing) => {
                self.phase = Phase::Preparing {
                    version: version.clone(),
                };
            }
            _ => return,
        }
        cx.notify();
    }

    fn downloaded(&mut self, result: Result<Prepared, String>, cx: &mut Context<Self>) {
        match result {
            Ok(prepared) => {
                self.phase = Phase::Ready(prepared);
                cx.notify();
                self.restart(cx);
            }
            Err(error) if error == flux_update::download::CANCELLED => {
                self.phase = Phase::Idle;
                cx.notify();
            }
            Err(error) => {
                log::warn!("updates: {error}");
                self.phase = Phase::Idle;
                cx.notify();
                let title = match &self.release {
                    Some(manifest) => trf("Couldn't update to Flux {0}", &[&manifest.version]),
                    None => tr("Couldn't update Flux").to_string(),
                };
                offer(
                    Notification::error(title)
                        .body(error)
                        .action(tr("Retry"), InstallUpdate)
                        .action(tr("Open Release Page"), OpenReleasePage)
                        .group(NotificationGroup::Updates),
                    cx,
                );
            }
        }
    }

    /// Stops the download; the archive's part is dropped quietly.
    pub(in crate::app::services::updates) fn cancel(&mut self, cx: &mut Context<Self>) {
        if let Phase::Downloading { cancel, .. } = &self.phase {
            cancel.store(true, Ordering::Relaxed);
            self.download += 1;
            self.phase = Phase::Idle;
            cx.notify();
        }
    }

    /// Quits Flux the usual way to install the update; keeping Flux open leaves it ready.
    pub(in crate::app::services::updates) fn restart(&mut self, cx: &mut Context<Self>) {
        let Phase::Ready(prepared) = &self.phase else {
            return;
        };
        let version = prepared.version.clone();
        self.restart_requested = true;
        dismiss_cards(cx);
        let this = cx.entity();
        cx.defer(move |cx| {
            crate::workspace::quit_to_update(cx, move |cx| {
                this.update(cx, |this, cx| {
                    this.restart_requested = false;
                    cx.notify();
                    let mut card = Notification::info(tr("Restart Flux to finish the update"))
                        .body(trf(
                            "Flux {0} is downloaded and checked: it installs when Flux restarts.",
                            &[&version],
                        ))
                        .action(tr("Restart Now"), RestartToUpdate)
                        .group(NotificationGroup::Updates);
                    card.sticky = true;
                    offer(card, cx);
                })
            });
        });
    }

    pub(in crate::app::services::updates) fn skip(&mut self, cx: &mut Context<Self>) {
        let Some(manifest) = &self.release else {
            return;
        };
        self.state.skipped = Some(manifest.version.to_string());
        self.state.save();
        dismiss_cards(cx);
        cx.notify();
    }

    /// Whether the version found was skipped.
    pub fn skipped(&self, version: &Version) -> bool {
        self.state.skipped.as_deref() == Some(version.to_string().as_str())
    }
}
