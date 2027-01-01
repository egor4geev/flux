use std::fmt::Write as _;

use flux_dap::AdapterRegistry;
use gpui::{App, AsyncWindowContext};

use crate::agents::tools::AnswerPage;
use crate::base::contributions;
use crate::debug::for_agents as debugging;
use crate::run::for_agents::summary;
use crate::workspace::Workspace;
use crate::workspace::run_tools::{Call, describe};

impl Call {
    /// `run_list_configs`: what can be run, what runs, what is debugged and with what.
    pub(super) async fn list(&self, cx: &mut AsyncWindowContext) -> Result<String, String> {
        let going = self.update(cx, |workspace, _, cx| Ok(self.what_goes_on(workspace, cx)))?;
        let plugins = self.update(cx, |_, _, cx| Ok(contributions::debug_adapters(cx)))?;
        let root = self.root.clone();
        let wanted = self.input["query"]
            .as_str()
            .unwrap_or_default()
            .to_lowercase();
        let offset = self.offset().unwrap_or(0);
        let listing = cx.background_executor().spawn(async move {
            let own = AdapterRegistry::default().with(plugins);
            let (registry, wrong) = match own.clone().with_project(&root) {
                Ok(registry) => (registry, None),
                Err(error) => (own, Some(error)),
            };
            let mut configurations = String::new();
            let mut found = 0;
            for config in flux_run::load_all(&root) {
                let words = format!("{} {}", config.name, config.display_command());
                if words.to_lowercase().contains(&wanted) {
                    found += 1;
                    configurations.push_str(&describe(&config, &root, &registry));
                    configurations.push('\n');
                }
            }
            let mut text = going;
            text.push_str(&configurations);
            if let Some(wrong) = wrong {
                let _ = writeln!(text, "note: {}\n", debugging::debug_error(&wrong));
            }
            text.push_str("debuggers for debug_attach:\n");
            for adapter in registry.all() {
                let _ = writeln!(text, "adapter: {} ({})", adapter.id, adapter.name);
            }
            AnswerPage {
                head: &format!("configurations: {found}"),
                text: &flux_run::clean(&text, false),
                offset: Some(offset),
                ..AnswerPage::default()
            }
            .write()
        });
        Ok(listing.await)
    }

    /// The runs of the panel and the debugging, each with its owner.
    fn what_goes_on(&self, workspace: &Workspace, cx: &App) -> String {
        let mut text = String::new();
        for run in workspace.run.panel.read(cx).tabs().iter() {
            let _ = writeln!(
                text,
                "{}\nname: {}\nstarted_by: {}\n",
                summary(run),
                run.request.config.name,
                self.owner(run.request.by.agent())
            );
        }
        if let Some(session) = workspace.debug.debugger.read(cx).session() {
            let _ = writeln!(
                text,
                "debug_id: {}\nstate: {}\nname: {}\nstarted_by: {}\n",
                session.number(),
                debugging::state_words(session.status()),
                session.title(),
                self.owner(session.agent())
            );
        }
        text
    }
}
