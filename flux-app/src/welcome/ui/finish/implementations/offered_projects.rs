use gpui::Context;
use gpui::prelude::*;

use crate::welcome::ui::finish::{Finish, recent_projects};
use crate::welcome::ui::guide::WelcomeGuide;

impl Finish {
    /// Reads the recent projects (in the background; the slide redraws when they are there).
    pub fn load(cx: &mut Context<WelcomeGuide>) -> Self {
        let read = cx.background_spawn(async move { recent_projects() });
        let load = cx.spawn(async move |this, cx| {
            let projects = read.await;
            this.update(cx, |guide, cx| {
                guide.finish.projects = projects;
                cx.notify();
            })
            .ok();
        });
        Self {
            projects: Vec::new(),
            _load: Some(load),
        }
    }
}
