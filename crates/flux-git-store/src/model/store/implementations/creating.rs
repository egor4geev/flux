//! A folder without a repository becomes one: what "Create Repository" of the branches menu does.

use gpui::{AppContext, Context};

use crate::api::GitDocument;
use crate::model::store::GitStore;
use flux_base::i18n::tr;

impl<E: GitDocument> GitStore<E> {
    /// The project's folder can become a repository: it is in none yet.
    pub fn can_create_repo(&self) -> bool {
        self.root.is_some() && self.repos.is_empty() && !self.discovering
    }

    /// Makes the project's folder a repository and takes it in.
    pub fn create_repo(&mut self, cx: &mut Context<Self>) {
        let Some(root) = self.root.clone().filter(|_| self.can_create_repo()) else {
            return;
        };
        self.discovering = true;
        cx.notify();
        let dir = root.clone();
        let created = cx.background_spawn(async move { flux_git::create_repo(&dir) });
        cx.spawn(async move |this, cx| {
            let created = created.await;
            this.update(cx, |this, cx| match created {
                Ok(()) => this.discover(root, cx),
                Err(error) => {
                    this.discovering = false;
                    this.notify_error(tr("Repository not created"), &error, cx);
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }
}
