use std::sync::Arc;
use std::time::Instant;

use crate::base::motion;
use crate::editor::model::blame::{date, shades, short_author};
use crate::editor::ui::blame::Annotations;

impl Annotations {
    pub(in crate::editor::ui::blame) fn set(&mut self, blame: flux_git::Blame) {
        self.labels = blame
            .commits
            .iter()
            .map(|commit| {
                (
                    date(commit.author_time).into(),
                    short_author(&commit.author).into(),
                )
            })
            .collect();
        self.author_chars = self
            .labels
            .iter()
            .map(|(_, author)| author.chars().count())
            .max()
            .unwrap_or(0);
        self.shades = shades(&blame.commits);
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
