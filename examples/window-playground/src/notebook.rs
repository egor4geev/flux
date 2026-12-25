//! A notebook over the landscape: a first step with a choice, a list with a search, a page to write
//! on, a strip at the bottom; a dialog over it.

use flux_plugin_api::host::ui;
use flux_plugin_api::view::*;
use flux_plugin_api::{UiEvent, tr};

pub(crate) const WINDOW: &str = "notebook";
/// The dialog that puts a note into a chat.
pub(crate) const SEND: &str = "send";

#[derive(PartialEq, Eq)]
enum Step {
    /// How to keep the notes.
    Start,
    /// The password is asked for.
    Locked,
    Open,
}

pub(crate) struct State {
    step: Step,
    password: bool,
    /// The opened note.
    note: Option<usize>,
    query: String,
}

const NOTES: [(&str, &str, &str); 4] = [
    ("Prism's palette", "04:51", "Keep the silver frame for the light theme. Check how the secondary labels read."),
    ("Ideas for the start", "yesterday", "Show the tasks that wait on the start screen."),
    ("Contrast in the dark schemes", "23 Dec", "Graphite's text: 12.4 to 1."),
    ("Questions for release 0.4 and what is left of 0.3", "18 Dec", "The order of the migration of the old profiles."),
];

impl State {
    pub(crate) fn new() -> Self {
        Self {
            step: Step::Start,
            password: false,
            note: None,
            query: String::new(),
        }
    }

    pub(crate) fn on_input(&mut self, element: &str, event: &UiEvent) {
        match (element, event) {
            ("key", UiEvent::Clicked) => self.password = false,
            ("password", UiEvent::Clicked) => self.password = true,
            ("continue" | "unlock", UiEvent::Clicked) => self.step = Step::Open,
            ("secret", UiEvent::Submitted(_)) => self.step = Step::Open,
            ("lock", UiEvent::Clicked) => self.step = Step::Locked,
            ("again", UiEvent::Clicked) => *self = Self::new(),
            ("new", UiEvent::Clicked) => self.note = Some(0),
            ("done", UiEvent::Clicked) => self.note = None,
            ("to-chat", UiEvent::Clicked) => return ui::show(SEND),
            ("notes", UiEvent::Activated(key)) => self.note = key.parse().ok(),
            ("search", UiEvent::Changed(text)) => self.query = text.to_lowercase(),
            _ => return,
        }
        self.render();
    }

    pub(crate) fn render(&self) {
        let view = match self.step {
            Step::Start => self.start(),
            Step::Locked => locked(),
            Step::Open => self.open(),
        };
        set_view(WINDOW, view);
    }

    fn start(&self) -> Element {
        let card = |id: &str, name: &str, about: &str, chosen: bool| {
            choice_card(
                id,
                chosen,
                [
                    text(&format!("{id}-name"), [span(&tr(name)).bold()]),
                    note(&format!("{id}-note"), &tr(about)),
                ],
            )
        };
        landscape(
            "start",
            400,
            [
                title("title", &tr("Only you see the notes")),
                note("about", &tr("They are kept encrypted on this computer.")),
                row(
                    "ways",
                    [
                        card("key", "A key on this computer", "The notes open with Flux", !self.password),
                        card("password", "A key and a password", "Flux asks for the password", self.password),
                    ],
                ),
                row(
                    "go",
                    [
                        spacer("go-gap"),
                        button("continue", &tr("Continue")).primary().into(),
                    ],
                ),
            ],
        )
        .icon("lock")
    }

    fn open(&self) -> Element {
        let list = pane(
            "index",
            262,
            [
                bar(
                    "index-bar",
                    [
                        search_field("search", "", &tr("Find a note")),
                        icon_button("new", "plus", &tr("New Note")),
                    ],
                ),
                self.list(),
            ],
        );
        let content = match self.note.and_then(|at| NOTES.get(at)) {
            Some(shown) => editor(shown),
            None => landscape(
                "none",
                340,
                [
                    title("none-title", &tr("A place of your own")),
                    note("none-about", &tr("Choose a note or start a new one.")),
                    button("new", &tr("New Note")).icon("plus").keys("cmd-n").into(),
                ],
            )
            .icon("lock"),
        };
        column(
            "root",
            [
                row("body", [list, content]),
                footer(
                    "foot",
                    [
                        label("kept", &tr("Encrypted on this computer")).icon("lock"),
                        spacer("foot-gap"),
                        button("lock", &tr("Protection")).look(Look::Menu).keys("cmd-l").into(),
                        icon_button("again", "settings", &tr("Start over")),
                    ],
                ),
            ],
        )
    }

    fn list(&self) -> Element {
        let mut tree = Tree::new().two_line().empty_text(&tr("No notes yet"));
        for (at, (name, time, text)) in NOTES.iter().enumerate() {
            let (name, text) = (tr(name), tr(text));
            if !name.to_lowercase().contains(&self.query) {
                continue;
            }
            let about = format!("{}  {text}", tr(time));
            tree.add(
                RowSpec::spans(&at.to_string(), vec![span(&name).bold()])
                    .subtitle(vec![span(&about).tone(Tone::Muted)]),
            );
        }
        tree.into_element("notes")
    }

    pub(crate) fn render_send(&self) {
        let shown = &NOTES[self.note.unwrap_or(0).min(NOTES.len() - 1)];
        set_view(
            SEND,
            column(
                "send-root",
                [
                    group(
                        "preview",
                        [column(
                            "preview-text",
                            [
                                text("preview-name", [span(&tr(shown.0)).bold()]),
                                label("preview-body", &tr(shown.2)),
                            ],
                        )],
                    ),
                    note("whose", &tr("After you send it, the agent gets the text and it stays in the chat's history.")),
                    footer(
                        "send-foot",
                        [
                            spacer("send-gap"),
                            button("back", &tr("Back")).look(Look::Quiet).into(),
                            button("add", &tr("Add to the Draft")).primary().into(),
                        ],
                    ),
                ],
            ),
        );
    }

    pub(crate) fn on_send(&mut self, element: &str, event: &UiEvent) {
        if matches!((element, event), ("back" | "add", UiEvent::Clicked)) {
            ui::hide(SEND);
        }
    }
}

fn editor((name, time, body): &(&str, &str, &str)) -> Element {
    page(
        "page",
        640,
        [
            name_field("name", &tr(name), &tr("Untitled")),
            note("meta", &format!("{} · {}", tr("A private note"), tr(time))),
            divider("line"),
            paper("body-text", &tr(body), &tr("Text of the note")),
            footer(
                "page-foot",
                [
                    icon_button("trash", "trash", &tr("Delete")),
                    spacer("page-gap"),
                    button("to-chat", &tr("To a Chat…")).icon("chat").look(Look::Quiet).into(),
                    button("done", &tr("Done")).primary().into(),
                ],
            ),
        ],
    )
}

fn locked() -> Element {
    landscape(
        "locked",
        400,
        [
            title("title", &tr("The notes are locked")),
            note("about", &tr("Enter the password to open them.")),
            column(
                "secret-column",
                [
                    text("secret-label", [span(&tr("Password")).bold()]),
                    password_field("secret", "", None),
                ],
            ),
            row(
                "unlock-row",
                [
                    button("forgot", &tr("Forgot the password?")).look(Look::Link).into(),
                    spacer("unlock-gap"),
                    button("unlock", &tr("Open")).primary().into(),
                ],
            ),
        ],
    )
    .icon("lock")
}
