//! A place to work in: the sections on the left, a page in the middle, a side on the right.

use flux_plugin_api::view::*;
use flux_plugin_api::{UiEvent, tr};

pub(crate) const WINDOW: &str = "workplace";

/// The width of the sections, of a page and of the side on the right.
const SECTIONS: u32 = 158;
const PAGE: u32 = 640;
const SIDE: u32 = 320;

#[derive(Default, Clone, Copy, PartialEq, Eq)]
enum Page {
    #[default]
    Connection,
    Sessions,
    Log,
}

pub(crate) struct State {
    page: Page,
    /// What to do with the messages that came while Flux was closed.
    late: usize,
    awake: bool,
    filter: usize,
}

impl Default for State {
    fn default() -> Self {
        Self {
            page: Page::default(),
            late: 0,
            awake: true,
            filter: 0,
        }
    }
}

impl State {
    pub(crate) fn on_input(&mut self, element: &str, event: &UiEvent) {
        match (element, event) {
            ("connection", _) => self.page = Page::Connection,
            ("sessions", _) => self.page = Page::Sessions,
            ("log", _) => self.page = Page::Log,
            ("awake", UiEvent::Toggled(on)) => self.awake = *on,
            (id, UiEvent::Clicked) => {
                if let Some(at) = number(id, "late-") {
                    self.late = at;
                } else if let Some(at) = number(id, "filter-") {
                    self.filter = at;
                } else {
                    return;
                }
            }
            _ => return,
        }
        self.render();
    }

    pub(crate) fn render(&self) {
        let page = match self.page {
            Page::Connection => self.connection(),
            Page::Sessions => sessions(),
            Page::Log => self.log(),
        };
        // The toolbar goes to the window's header: a state and icons only.
        let header = toolbar(
            "header",
            [
                status("state", &tr("Works"), Tone::Success),
                icon_button("settings", "settings", &tr("Settings")),
            ],
        );
        let section = |id: &str, label: &str, icon: &str, page: Page| {
            let section = button(id, &tr(label)).icon(icon);
            match self.page == page {
                true => section.primary(),
                false => section,
            }
        };
        let sections = pane(
            "sections",
            SECTIONS,
            [navigation(
                "pages",
                [
                    section("connection", "Connection", "plug", Page::Connection),
                    section("sessions", "Sessions", "chat", Page::Sessions).badge("3"),
                    section("log", "Log", "history", Page::Log),
                ],
            )],
        );
        set_view(
            WINDOW,
            column("root", [header, row("body", [sections, page, side()])]),
        );
    }

    fn connection(&self) -> Element {
        let line = |id: &str, name: &str, about: &str| {
            column(
                &format!("{id}-text"),
                [
                    label(&format!("{id}-name"), &tr(name)),
                    note(&format!("{id}-note"), &tr(about)),
                ],
            )
        };
        let late = ["Ask", "Always run", "Don't run"];
        let choice = late.iter().enumerate().map(|(at, label)| {
            let part = button(&format!("late-{at}"), &tr(label));
            if at == self.late {
                part.primary()
            } else {
                part
            }
        });
        page(
            "connection-page",
            PAGE,
            [
                title("title", &tr("Connection")),
                note("about", &tr("Agents from a phone through your own bot.")),
                heading("bot", &tr("Bot")),
                group(
                    "bot-group",
                    [
                        setting(
                            "token",
                            [
                                line("token", "Bot token", "Kept encrypted on this computer."),
                                password_field("token-field", "", Some("123456:ABC…")),
                                button("clear", &tr("Clear")).into(),
                            ],
                        ),
                        setting(
                            "connected",
                            [
                                line("connected", "Connection", "The bot answers only you."),
                                status("connected-state", &tr("Works"), Tone::Success),
                            ],
                        ),
                    ],
                ),
                heading("late", &tr("Messages sent while Flux was closed")),
                segments("late-choice", choice),
                heading("computer", &tr("Computer")),
                group(
                    "computer-group",
                    [setting(
                        "awake-line",
                        [
                            line(
                                "awake",
                                "Stay awake on power",
                                "A closed lid puts a laptop to sleep anyway.",
                            ),
                            switch("awake", "", self.awake),
                        ],
                    )],
                ),
                row(
                    "actions",
                    [
                        button("check", &tr("Check")).primary().into(),
                        button("docs", &tr("How it works")).look(Look::Quiet).into(),
                        spacer("actions-gap"),
                        button("unlink", &tr("Unlink…")).look(Look::Danger).into(),
                    ],
                ),
            ],
        )
    }

    fn log(&self) -> Element {
        let filters = ["All", "Commands", "Decisions", "Failures"];
        let filters = filters.iter().enumerate().map(|(at, label)| {
            let part = button(&format!("filter-{at}"), &tr(label));
            if at == self.filter {
                part.primary()
            } else {
                part
            }
        });
        let lines = [
            ("11:42", "shield", "Permission: cargo test", "Allowed from the phone"),
            ("11:31", "gauge", "/context", "Context 38%"),
            ("09:12", "warning", "No connection", "Came back in 40 s"),
        ];
        page(
            "log-page",
            PAGE,
            [
                title("title", &tr("Log")),
                note("about", &tr("What came from the phone and how it ended.")),
                row(
                    "log-bar",
                    [
                        segments("filters", filters),
                        spacer("log-gap"),
                        button("clear-log", &tr("Clear")).look(Look::Quiet).into(),
                    ],
                ),
                group(
                    "log-lines",
                    lines.iter().enumerate().map(|(at, (time, icon, name, end))| {
                        let id = |part: &str| format!("line-{at}-{part}");
                        setting(
                            &id("row"),
                            [column(
                                &id("text"),
                                [
                                    label(&id("name"), &format!("{time}  {}", tr(name)))
                                        .icon(icon),
                                    note(&id("end"), &tr(end)),
                                ],
                            )],
                        )
                    }),
                ),
            ],
        )
    }
}

fn sessions() -> Element {
    let sessions = [
        ("Palette for the dark theme", "Waits for an answer", true),
        ("Review of the settings window", "Done", false),
        ("Settings migration 0.9 → 0.10", "Done", false),
    ];
    page(
        "sessions-page",
        PAGE,
        [
            title("title", &tr("Sessions")),
            note("about", &tr("A session can go on from the phone.")),
            group(
                "sessions-list",
                sessions.iter().enumerate().map(|(at, (name, state, open))| {
                    let id = |part: &str| format!("session-{at}-{part}");
                    let text = column(
                        &id("text"),
                        [
                            label(&id("name"), &tr(name)).icon("claude"),
                            note(&id("state"), &tr(state)),
                        ],
                    );
                    let mut parts = vec![text];
                    if *open {
                        parts.push(status(&id("open"), &tr("Topic open"), Tone::Success));
                        parts.push(button(&id("show"), &tr("Show")).into());
                    } else {
                        parts.push(button(&id("go"), &tr("Go on from the phone")).into());
                    }
                    setting(&id("row"), parts)
                }),
            ),
        ],
    )
}

/// The right side: nothing to show yet.
fn side() -> Element {
    pane(
        "side",
        SIDE,
        [middle(
            "side-empty",
            240,
            [
                title("side-title", &tr("Chat with the bot")),
                note(
                    "side-note",
                    &tr("Shows up here once the bot is connected and linked."),
                ),
            ],
        )
        .icon("phone")],
    )
}

fn number(id: &str, prefix: &str) -> Option<usize> {
    id.strip_prefix(prefix)?.parse().ok()
}
