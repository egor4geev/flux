use std::sync::Arc;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use crate::model::blame::{heat, short_day, surname};
use crate::ui::blame::Annotations;
use flux_base::motion;
use flux_platform::time::local_utc_offset;

impl Annotations {
    pub(in crate::ui::blame) fn set(&mut self, blame: flux_git::Blame) {
        let local = |time: i64| time + i64::from(local_utc_offset(time));
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |since| since.as_secs() as i64);
        self.labels = blame
            .commits
            .iter()
            .map(|commit| {
                let day = short_day(local(now), local(commit.author_time));
                (day.into(), surname(&commit.author).to_string().into())
            })
            .collect();
        self.heat = heat(&blame.commits);
        self.commits = Arc::new(blame.commits);
        self.lines = blame.lines;
        if !self.loaded && motion::enabled() {
            self.loaded_at = Some(Instant::now());
        }
        self.loaded = true;
        self.messages.clear();
        self.popup = None;
        self.hovered = None;
    }
}
