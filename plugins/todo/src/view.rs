//! What the window shows: the scope under its header, the files with their items, a count at the
//! bottom — or, in the middle, why there are none and what to do.

use flux_plugin_api::host::ui::Tone;
use flux_plugin_api::view::*;
use flux_plugin_api::{setting, tr, trf};

use crate::model::{self, File};
use crate::{Problem, Scan, Scope, Todo, WINDOW};

/// The width of the words in the middle of the window.
const MIDDLE: u32 = 260;

impl Todo {
    pub(crate) fn render(&self) {
        let mut elements = vec![self.header(), self.choice()];
        match &self.scan {
            Scan::None => elements.push(match self.searching {
                true => middle(
                    "searching",
                    MIDDLE,
                    [
                        note("searching-text", &tr("Searching…")),
                        progress("progress", None),
                    ],
                ),
                false => middle("nothing", MIDDLE, []),
            }),
            Scan::Failed(problem) => elements.push(problem_view(problem)),
            Scan::Done { files, truncated } => match self.visible(files) {
                Err(empty) => elements.push(*empty),
                Ok(files) if files.is_empty() => elements.push(self.nothing_found()),
                Ok(files) => {
                    let mut tree = Tree::new();
                    for file in &files {
                        self.add_file(&mut tree, file);
                    }
                    elements.push(
                        tree.into_element(&format!("items-{}", self.generation))
                            .look(Look::Wrapped),
                    );
                    elements.push(self.summary(&files, *truncated));
                }
            },
        }
        set_view(WINDOW, column("root", elements));
    }

    /// The buttons of the window's header: with a folded file — expand them all, else collapse.
    fn header(&self) -> Element {
        let folding = match self.folded.is_empty() {
            true => icon_button("collapse-all", "collapse-all", &tr("Collapse All")),
            false => icon_button("expand-all", "expand-all", &tr("Expand All")),
        };
        toolbar(
            "toolbar",
            [icon_button("refresh", "refresh", &tr("Refresh")), folding],
        )
    }

    fn choice(&self) -> Element {
        let part = |id: &str, label: &str, scope: Scope| {
            let part = button(id, label);
            match self.scope == scope {
                true => part.primary(),
                false => part,
            }
        };
        bar(
            "choice",
            [segments(
                "scope",
                [
                    part("scope-project", &tr("Project"), Scope::Project),
                    part("scope-file", &tr("Current File"), Scope::CurrentFile),
                ],
            )],
        )
    }

    /// The files the scope shows, or why there are none.
    fn visible<'a>(&self, files: &'a [File]) -> Result<Vec<&'a File>, Box<Element>> {
        if self.scope == Scope::Project {
            return Ok(files.iter().collect());
        }
        let Some(active) = &self.active else {
            return Err(Box::new(empty(
                "file",
                &tr("No file is open"),
                &tr("Open a file to see its TODO items."),
            )));
        };
        let root = self.root.as_deref();
        let Some(path) = root.and_then(|root| model::relative(root, active)) else {
            return Err(Box::new(empty(
                "file",
                &tr("The file is not in the project"),
                &tr("Only the project's files are searched."),
            )));
        };
        Ok(files.iter().filter(|file| file.path == path).collect())
    }

    fn nothing_found(&self) -> Element {
        let patterns: Vec<String> = setting("patterns").unwrap_or_default();
        let hint = match model::words(&patterns) {
            Some(words) => trf(
                "{0} comments will show up here.",
                &[&words.join(&format!(" {} ", tr("and")))],
            ),
            None => tr("Lines that match the patterns will show up here."),
        };
        let title = match self.scope {
            Scope::Project => tr("No TODO items"),
            Scope::CurrentFile => tr("No TODO items in this file"),
        };
        empty("check-circle", &title, &hint)
    }

    /// A file's row and the rows of its items.
    fn add_file(&self, tree: &mut Tree, file: &File) {
        let (name, folder) = model::split_path(&file.path);
        let mut row = RowSpec::new(&model::file_key(&file.path), name)
            .icon(&format!("file:{name}"))
            .badge(&file.items.len().to_string());
        if !folder.is_empty() {
            row = row.subtitle(vec![span(folder).tone(Tone::Muted)]);
        }
        if self.expanded {
            row = row.expanded();
        }
        let parent = tree.add(row);
        for item in &file.items {
            let (mark, text) = model::marked(item);
            let mut row = RowSpec::new(&model::item_key(&file.path, item), &text)
                .detail(&(item.line + 1).to_string());
            if let Some(mark) = mark {
                let tone = match mark.to_lowercase().contains("fix") {
                    true => Tone::Warning,
                    false => Tone::Accent,
                };
                row = row.tag(&mark, tone);
            }
            tree.add_child(parent, row);
        }
    }

    /// The line at the bottom: how many there are, or that a search runs over them.
    fn summary(&self, files: &[&File], truncated: bool) -> Element {
        let (items, count) = model::count(files.iter().copied());
        let text = if self.searching {
            tr("Searching…")
        } else if truncated && self.scope == Scope::Project {
            trf("First {0} · files: {1}", &[&items, &count])
        } else {
            trf("TODO: {0} · files: {1}", &[&items, &count])
        };
        footer("foot", [label("summary", &text)])
    }
}

fn empty(icon: &str, title_text: &str, hint: &str) -> Element {
    middle(
        "empty",
        MIDDLE,
        [title("empty-title", title_text), note("empty-hint", hint)],
    )
    .icon(icon)
}

fn problem_view(problem: &Problem) -> Element {
    let settings = |label: &str| button("settings", label).into();
    match problem {
        Problem::NoFolder => empty(
            "folder",
            &tr("No folder is open"),
            &tr("Open a folder to see its TODO items."),
        ),
        Problem::NoPatterns => middle(
            "empty",
            MIDDLE,
            [
                title("empty-title", &tr("No patterns")),
                note("empty-hint", &tr("Add them in Settings → TODO.")),
                settings(&tr("Open Settings")),
            ],
        )
        .icon("checklist"),
        Problem::BadPattern(pattern, reason) => {
            let mut parts = vec![title("empty-title", &tr("Invalid pattern"))];
            if let Some(pattern) = pattern {
                parts.push(text("pattern", [span(pattern).code()]));
            }
            parts.push(note("empty-hint", reason));
            parts.push(settings(&tr("Fix")));
            middle("empty", MIDDLE, parts).icon("warning")
        }
        Problem::Other(error) => middle(
            "empty",
            MIDDLE,
            [
                title("empty-title", &tr("Couldn't search the project")),
                note("empty-hint", error),
                button("refresh", &tr("Try Again")).icon("refresh").into(),
            ],
        )
        .icon("warning"),
    }
}
