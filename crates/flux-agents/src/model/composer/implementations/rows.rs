use crate::model::composer::{Item, Suggestions};
use flux_agent::{Session, SlashCommand};
use flux_base::i18n::tr;
use flux_search::match_list;

/// The rows of the list for `@` and `/`.
const LIST_ROWS: usize = 8;

/// Flux's own slash command: the history popup instead of the CLI's terminal-only `/resume`.
pub(in crate::model::composer) const RESUME: &str = "resume";

/// Flux's own slash command: renames the current session (dialog when called without arguments).
pub(in crate::model::composer) const RENAME: &str = "rename";

/// Collects the visible file matches on the UI thread.
pub(crate) fn file_rows(open: &mut Suggestions) -> Vec<Item> {
    let Some(files) = &mut open.files else {
        return Vec::new();
    };
    let count = files.matcher.match_count().min(LIST_ROWS);
    (0..count)
        .filter_map(|index| files.matcher.get(index))
        .map(|found| Item::File {
            path: found.path.to_string(),
            positions: found.positions,
        })
        .collect()
}

/// Matches Flux and session commands on the UI thread.
pub(crate) fn command_rows(query: &str, model: &Session) -> Vec<Item> {
    // Flux's `/resume` and `/rename` first, then the CLI's commands.
    let resume = SlashCommand {
        name: RESUME.to_string(),
        description: tr("Resume a session of this project").to_string(),
        argument_hint: None,
        aliases: Vec::new(),
        builtin: true,
    };
    let rename = SlashCommand {
        name: RENAME.to_string(),
        description: tr("Rename Session").to_string(),
        argument_hint: Some(tr("Session name").to_string()),
        aliases: Vec::new(),
        builtin: true,
    };
    let enhance = SlashCommand {
        name: "enhance".into(),
        description: tr("Preview local prompt enhancement").to_string(),
        argument_hint: Some(tr("Prompt to enhance").to_string()),
        aliases: Vec::new(),
        builtin: true,
    };
    let commands: Vec<&SlashCommand> = [&resume, &rename, &enhance]
        .into_iter()
        .chain(model.commands.iter().filter(|command| {
            !command.name.starts_with("__")
                && command.name != RESUME
                && command.name != RENAME
                && command.name != "enhance"
                && !model.info.terminal_commands.contains(&command.name)
        }))
        .collect();
    let names: Vec<&str> = commands.iter().map(|c| c.name.as_str()).collect();
    match_list(query, &names)
        .into_iter()
        .take(LIST_ROWS)
        .map(|found| {
            let command = commands[found.index];
            Item::Command {
                name: command.name.clone(),
                hint: command.argument_hint.clone(),
                description: command.description.clone(),
                positions: found.positions,
            }
        })
        .collect()
}

#[test]
fn command_rows_keep_flux_commands_once_and_skip_hidden_and_terminal_commands() {
    let mut model = Session::new(flux_agent::AgentId::from("claude"), Default::default());
    model.info.terminal_commands.push("login".into());
    model.commands = ["resume", "rename", "enhance", "__internal", "login", "review"]
        .into_iter()
        .map(|name| SlashCommand {
            name: name.into(),
            description: String::new(),
            argument_hint: None,
            aliases: Vec::new(),
            builtin: false,
        })
        .collect();
    let rows = command_rows("", &model);
    assert_eq!(
        rows.iter().map(Item::replacement).collect::<Vec<_>>(),
        ["/resume ", "/rename ", "/enhance ", "/review "]
    );
}

#[test]
fn file_rows_wait_for_search_and_quote_spaces_on_replacement() {
    let mut open = Suggestions {
        token: crate::model::composer::token_at("@a", 2).unwrap(),
        files: None,
        selected: 0,
    };
    assert!(file_rows(&mut open).is_empty());
    let file = Item::File {
        path: "a b.rs".into(),
        positions: vec![0],
    };
    assert_eq!(file.replacement(), "@\"a b.rs\" ");
}
