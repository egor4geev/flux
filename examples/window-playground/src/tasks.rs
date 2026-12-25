//! A list in the left island: its menu and icons in the header, a choice, a search, rows as tall as
//! their texts, a line at the bottom.

use flux_plugin_api::view::*;
use flux_plugin_api::{UiEvent, tr, trf};

pub(crate) const WINDOW: &str = "tasks";

#[derive(Default, Clone, Copy, PartialEq, Eq)]
enum Shown {
    #[default]
    Tasks,
    Files,
}

#[derive(Default)]
pub(crate) struct State {
    shown: Shown,
    query: String,
    folder: usize,
}

/// A task: its key, its name, when it is due and how pressing that is.
const TASKS: [(&str, &str, &str, &str, Tone); 5] = [
    ("Waiting for you", "PRISM-147", "Color::hex fails on an empty string", "22 Dec · overdue", Tone::Error),
    ("In progress", "PRISM-142", "Palette for the dark theme: check the contrast of the secondary text", "24 Dec · tomorrow", Tone::Warning),
    ("In progress", "PRISM-149", "Export of the palette to CSS variables and tokens for the designers", "", Tone::Muted),
    ("To do", "PRISM-151", "Light theme: a new scheme of surfaces", "30 Dec", Tone::Muted),
    ("Review", "PRISM-138", "Tests of the color parser", "", Tone::Muted),
];

/// A file and its places: the line, the mark, the text.
const PLACES: [(&str, &str, &[(&str, &str, &str)]); 3] = [
    ("main.rs", "src", &[("13", "TODO", "choose the theme with the --theme flag")]),
    (
        "color.rs",
        "src/colors",
        &[
            ("15", "TODO", "return an error instead of expect"),
            ("16", "TODO", "take the short form #RGB and the alpha channel"),
            ("17", "FIXME", "hex(\"\") panics"),
        ],
    ),
    ("check.yml", ".github/workflows", &[("8", "FIXME", "cache target, the check takes four minutes")]),
];

impl State {
    pub(crate) fn on_input(&mut self, element: &str, event: &UiEvent) {
        match (element, event) {
            ("tasks", UiEvent::Clicked) => self.shown = Shown::Tasks,
            ("files", UiEvent::Clicked) => self.shown = Shown::Files,
            ("search", UiEvent::Changed(text)) => self.query = text.to_lowercase(),
            (id, UiEvent::Clicked) => match id.strip_prefix("folder-").map(str::parse) {
                Some(Ok(folder)) => self.folder = folder,
                _ => return,
            },
            _ => return,
        }
        self.render();
    }

    pub(crate) fn render(&self) {
        let part = |id: &str, label: &str, shown: Shown| {
            let part = button(id, &tr(label));
            match self.shown == shown {
                true => part.primary(),
                false => part,
            }
        };
        let header = toolbar(
            "header",
            [
                button("account", &tr("Personal")).look(Look::Menu).into(),
                icon_button("refresh", "refresh", &tr("Refresh")),
                icon_button("more", "more", &tr("More")),
            ],
        );
        let mut parts = vec![
            header,
            bar(
                "choice",
                [segments(
                    "shown",
                    [
                        part("tasks", "Tasks", Shown::Tasks),
                        part("files", "Files", Shown::Files),
                    ],
                )],
            ),
        ];
        let count = match self.shown {
            Shown::Tasks => {
                let folders = [("All", ""), ("Work", "2"), ("Close", "")];
                parts.push(bar(
                    "search-bar",
                    [search_field("search", "", &tr("A key or words"))],
                ));
                parts.push(bar(
                    "folders",
                    [chips(
                        "folder",
                        folders.iter().enumerate().map(|(at, (label, badge))| {
                            let mut chip = button(&format!("folder-{at}"), &tr(label));
                            if at == self.folder {
                                chip = chip.primary();
                            }
                            match badge.is_empty() {
                                true => chip,
                                false => chip.badge(badge),
                            }
                        }),
                    )],
                ));
                let (tree, count) = self.tasks();
                parts.push(tree);
                count
            }
            Shown::Files => {
                parts.push(files());
                PLACES.iter().map(|(.., places)| places.len()).sum()
            }
        };
        parts.push(footer(
            "foot",
            [label("count", &trf("In the list: {0}", &[&count]))],
        ));
        set_view(WINDOW, column("root", parts));
    }

    fn tasks(&self) -> (Element, usize) {
        let mut tree = Tree::new().empty_text(&tr("Nothing found"));
        let mut groups: Vec<(&str, u32)> = Vec::new();
        let mut count = 0;
        for (group, key, name, due, tone) in &TASKS {
            let name = tr(name);
            if !name.to_lowercase().contains(&self.query) && !key.to_lowercase().contains(&self.query)
            {
                continue;
            }
            count += 1;
            let parent = match groups.iter().find(|(known, _)| known == group) {
                Some((_, parent)) => *parent,
                None => {
                    let parent = tree.add(RowSpec::new(group, &tr(group)));
                    groups.push((group, parent));
                    parent
                }
            };
            let row = RowSpec::spans(key, vec![span(key).code()]).subtitle(vec![span(&name)]);
            tree.add_child(
                parent,
                match due.is_empty() {
                    true => row,
                    false => row.tag(&tr(due), *tone),
                },
            );
        }
        (tree.into_element("list").look(Look::Wrapped), count)
    }
}

fn files() -> Element {
    let mut tree = Tree::new();
    for (name, folder, places) in &PLACES {
        let file = tree.add(
            RowSpec::new(name, name)
                .icon(&format!("file:{name}"))
                .subtitle(vec![span(folder).tone(Tone::Muted)])
                .badge(&places.len().to_string())
                .expanded(),
        );
        for (line, mark, text) in *places {
            let tone = match *mark {
                "FIXME" => Tone::Warning,
                _ => Tone::Accent,
            };
            tree.add_child(
                file,
                RowSpec::new(&format!("{name}:{line}"), &tr(text))
                    .tag(mark, tone)
                    .detail(line),
            );
        }
    }
    tree.into_element("places").look(Look::Wrapped)
}
