use std::path::Path;

use gpui::{App, Window};

use crate::i18n::trf;
use crate::workspace::{TabItem, Workspace, document_name};

impl Workspace {
    /// The window title "● name — project", derived from the active tab (a terminal tab: "zsh —
    /// project"; without a project: "— Flux"), and a dot on the red button if there are unsaved
    /// changes. We call into the platform only when something has changed.
    pub(in crate::workspace) fn update_title(&mut self, window: &mut Window, cx: &App) {
        let project = self.root.as_deref().and_then(Path::file_name).map_or_else(
            || "Flux".to_string(),
            |name| name.to_string_lossy().into_owned(),
        );
        let title = match self.active_item() {
            Some(TabItem::Editor(editor)) => {
                let document = editor.read(cx).document();
                let modified = if document.is_modified() { "● " } else { "" };
                format!("{modified}{} — {project}", document_name(document))
            }
            Some(TabItem::Terminal(group)) => format!("{} — {project}", group.read(cx).title(cx)),
            Some(TabItem::Diff(view)) => {
                trf("{0} (diff) — {1}", &[&view.read(cx).title(), &project])
            }
            Some(TabItem::Merge(view)) => {
                trf("{0} (merge) — {1}", &[&view.read(cx).title(), &project])
            }
            Some(TabItem::Log(view)) => format!("{} — {project}", view.read(cx).title()),
            Some(TabItem::Agent(chat)) => {
                format!("{} — {project}", chat.read(cx).session().read(cx).title())
            }
            Some(TabItem::Image(view)) => format!("{} — {project}", view.read(cx).title()),
            Some(TabItem::Plugin(_, view)) => format!("{} — {project}", view.read(cx).title()),
            None => project.clone(),
        };
        if title != self.title {
            window.set_window_title(&title);
            self.title = title;
        }
        let edited = self.tabs.iter().any(|tab| tab.item.is_modified(cx));
        if edited != self.edited {
            window.set_window_edited(edited);
            self.edited = edited;
        }
    }
}
