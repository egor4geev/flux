//! API 0.12: a view with looks, the chats open in the window, a text for a chat's field.

use flux_plugin_api::view::*;
use flux_plugin_api::{CommandContext, agent, notify};

pub fn run(command: &str, context: &CommandContext) {
    match command {
        "view" => set_view(
            "notes",
            row(
                "root",
                [
                    pane("list", 210, [search_field("search", "", "Search")]),
                    paper("text", "Hello", "Text"),
                    button("new", "New").look(Look::Quiet).keys("cmd-n").into(),
                ],
            ),
        ),
        "plain" => set_view("notes", label("text", "Hello")),
        "chats" => {
            let chats: Vec<String> = agent::open_chats()
                .into_iter()
                .map(|chat| format!("{} {} {}", chat.id, chat.title, chat.active))
                .collect();
            notify::info(&format!("chats: {}", chats.join(", ")));
        }
        "draft" => {
            let chat = context.argument.as_deref().unwrap_or_default();
            let title = match agent::add_to_draft(chat, "From a note") {
                Ok(()) => "added".to_string(),
                Err(err) => format!("not added: {err}"),
            };
            notify::info(&title);
        }
        other => {
            notify::info(&format!("unknown command v12:{other}"));
        }
    }
}
