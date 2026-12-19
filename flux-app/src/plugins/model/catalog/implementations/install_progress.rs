use std::sync::atomic::Ordering;

use crate::i18n::{tr, trf};
use crate::plugins::model::catalog::InstallProgress;

impl InstallProgress {
    /// The part downloaded (0–1); none while the size isn't known.
    pub fn fraction(&self) -> Option<f32> {
        let total = self.total.load(Ordering::Relaxed);
        (total > 0).then(|| (self.done.load(Ordering::Relaxed) as f32 / total as f32).min(1.))
    }

    pub fn installing(&self) -> bool {
        self.installing.load(Ordering::Relaxed)
    }

    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::Relaxed);
    }

    /// "Downloading 45%", "Installing…".
    pub fn label(&self) -> String {
        if self.installing() {
            return tr("Installing…").to_string();
        }
        match self.fraction() {
            Some(fraction) => trf("Downloading {0}%", &[&((fraction * 100.).round() as u32)]),
            None => tr("Downloading…").to_string(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn progress_is_shared_and_capped_at_completion() {
        let progress = InstallProgress::default();
        let worker = progress.clone();
        assert_eq!(progress.fraction(), None);
        worker.total.store(10, Ordering::Relaxed);
        worker.done.store(5, Ordering::Relaxed);
        assert_eq!(progress.fraction(), Some(0.5));
        worker.done.store(11, Ordering::Relaxed);
        assert_eq!(progress.fraction(), Some(1.0));
        progress.cancel();
        assert!(worker.cancel.load(Ordering::Relaxed));
    }
}
