//! Changes in the text of `.flux/run.toml` that leave alone what they aren't about.

use std::collections::BTreeMap;

use toml_edit::{Array, ArrayOfTables, DocumentMut, Item, Table, Value};

use super::storage::{infer, parse_toml, render_single_toml_preview};
use crate::{RunConfig, RunError};

/// `raw` with `configs` for its entries, in their order. An entry that was in the file is known by
/// its id, `proj-1` for the first; one that has just been edited has none and stands where it stood.
pub(super) fn edit(raw: &str, configs: &[RunConfig]) -> Result<String, RunError> {
    let old = parse_toml(raw)?.configs;
    let mut document: DocumentMut = raw.parse().map_err(invalid)?;
    let entries = match document.remove("run") {
        Some(entries) => entries.into_array_of_tables().unwrap_or_default(),
        None => ArrayOfTables::new(),
    };
    let mut entries: Vec<Option<Table>> = entries.into_iter().map(Some).collect();
    let places = places(&old, configs);
    let mut next = ArrayOfTables::new();
    // The comments of removed entries that weren't about them.
    let mut left = String::new();
    let mut asked = configs.iter().zip(&places).peekable();
    for index in 0..=entries.len() {
        while let Some((config, place)) = asked.next_if(|(_, place)| {
            place.is_none_or(|place| place == index) || index == entries.len()
        }) {
            let kept =
                place.and_then(|place| Some((entries.get_mut(place)?.take()?, old.get(place)?)));
            let mut table = match kept {
                Some((mut table, before)) => {
                    change(&mut table, before, config);
                    if before.debug != config.debug {
                        change_debug(&mut table, config)?;
                    }
                    table
                }
                None => new_entry(config)?,
            };
            if !left.is_empty() {
                let own = prefix(&table);
                table
                    .decor_mut()
                    .set_prefix(std::mem::take(&mut left) + &own);
            }
            next.push(table);
        }
        let is_removed = !places.contains(&Some(index));
        if let Some(table) = entries
            .get(index)
            .and_then(Option::as_ref)
            .filter(|_| is_removed)
        {
            left.push_str(detached(&prefix(table)));
        }
    }
    if !next.is_empty() {
        document.insert("run", Item::ArrayOfTables(next));
    }
    if !left.is_empty() {
        let rest = document.trailing().as_str().unwrap_or_default().to_string();
        document.set_trailing(left + &rest);
    }
    let text = document.to_string();
    // The entries that are new came with other line ends.
    Ok(match raw.contains("\r\n") {
        true => text.replace("\r\n", "\n").replace('\n', "\r\n"),
        false => text,
    })
}

fn invalid(error: toml_edit::TomlError) -> RunError {
    RunError::InvalidToml(error.message().into())
}

/// Which of the entries in the file every configuration is.
fn places(old: &[RunConfig], configs: &[RunConfig]) -> Vec<Option<usize>> {
    let mut taken = vec![false; old.len()];
    let mut places: Vec<Option<usize>> = configs
        .iter()
        .map(|config| {
            let place = old.iter().position(|old| old.id == config.id)?;
            (!std::mem::replace(&mut taken[place], true)).then_some(place)
        })
        .collect();
    for (index, place) in places.iter_mut().enumerate() {
        if place.is_none() && configs[index].id.is_empty() && taken.get(index) == Some(&false) {
            taken[index] = true;
            *place = Some(index);
        }
    }
    places
}

/// Writes what differs. What the file doesn't say because it goes without saying stays unsaid.
fn change(table: &mut Table, before: &RunConfig, after: &RunConfig) {
    let mut set = |key: &str, before: Option<Value>, after: Option<Value>| {
        if before.as_ref().map(Value::to_string) == after.as_ref().map(Value::to_string) {
            return;
        }
        match after {
            Some(after) => put(table, key, after),
            None => {
                table.remove(key);
            }
        }
    };
    let list =
        |args: &[String]| (!args.is_empty()).then(|| Value::from(args.iter().collect::<Array>()));
    let text = |text: &Option<String>| text.as_deref().map(Value::from);
    set(
        "name",
        Some((&before.name).into()),
        Some((&after.name).into()),
    );
    let kind = |config: &RunConfig| Some(config.kind.as_str().into());
    set("kind", kind(before), kind(after));
    set(
        "command",
        Some((&before.command).into()),
        Some((&after.command).into()),
    );
    set("args", list(&before.args), list(&after.args));
    set("cwd", text(&before.cwd), text(&after.cwd));
    set(
        "pre_launch",
        text(&before.pre_launch),
        text(&after.pre_launch),
    );
    // The language that isn't written goes by the command, which may have changed.
    let said = match table.contains_key("language") {
        true => before.language,
        false => infer(&after.command, &after.args),
    };
    if said != after.language
        && let Ok(toml::Value::String(language)) = toml::Value::try_from(after.language)
    {
        put(table, "language", language.into());
    }
    change_env(table, before, after);
}

fn change_env(table: &mut Table, before: &RunConfig, after: &RunConfig) {
    let old: BTreeMap<_, _> = before.env.iter().cloned().collect();
    let new: BTreeMap<_, _> = after.env.iter().cloned().collect();
    if old == new {
        return;
    }
    if new.is_empty() {
        table.remove("env");
        return;
    }
    let env = table
        .entry("env")
        .or_insert_with(|| Item::Table(Table::new()));
    let Some(env) = env.as_table_like_mut() else {
        return;
    };
    for name in old.keys().filter(|name| !new.contains_key(*name)) {
        env.remove(name);
    }
    for (name, value) in new
        .iter()
        .filter(|(name, value)| old.get(*name) != Some(value))
    {
        match env.get_mut(name).and_then(Item::as_value_mut) {
            Some(old) => replace(old, value.into()),
            None => {
                env.insert(name, Item::Value(value.into()));
            }
        }
    }
}

/// Written whole: its `arguments` are the adapter's, in whatever shape it likes them.
fn change_debug(table: &mut Table, after: &RunConfig) -> Result<(), RunError> {
    table.remove("debug");
    if let Some(debug) = new_entry(after)?.remove("debug") {
        table.insert("debug", debug);
    }
    Ok(())
}

/// A value in the place of another one, with the comment after it.
fn put(table: &mut Table, key: &str, value: Value) {
    match table.get_mut(key).and_then(Item::as_value_mut) {
        Some(old) => replace(old, value),
        None => {
            table.insert(key, Item::Value(value));
        }
    }
}

fn replace(old: &mut Value, mut value: Value) {
    *value.decor_mut() = old.decor().clone();
    *old = value;
}

fn new_entry(config: &RunConfig) -> Result<Table, RunError> {
    let text = render_single_toml_preview(config);
    let mut document: DocumentMut = text.parse().map_err(invalid)?;
    let entry = document
        .remove("run")
        .and_then(|entries| entries.into_array_of_tables().ok())
        .and_then(|entries| entries.into_iter().next());
    let mut entry =
        entry.ok_or_else(|| RunError::InvalidToml("Cannot serialize run entries".into()))?;
    free(&mut entry);
    entry.decor_mut().set_prefix("\n");
    Ok(entry)
}

/// Written after what is before it, not where it was in a text of its own.
fn free(table: &mut Table) {
    table.set_position(None);
    for (_, item) in table.iter_mut() {
        if let Some(inner) = item.as_table_mut() {
            free(inner);
        } else if let Some(entries) = item.as_array_of_tables_mut() {
            entries.iter_mut().for_each(free);
        }
    }
}

fn prefix(table: &Table) -> String {
    let prefix = table.decor().prefix().and_then(|prefix| prefix.as_str());
    prefix.unwrap_or_default().to_string()
}

/// The comments above an entry that an empty line separates from it: they are about the file.
fn detached(prefix: &str) -> &str {
    let edge = ["\n\n", "\n\r\n"]
        .iter()
        .filter_map(|edge| Some(prefix.rfind(edge)? + edge.len()))
        .max()
        .unwrap_or(0);
    let head = &prefix[..edge];
    if head.trim().is_empty() { "" } else { head }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::RunDebug;

    const FILE: &str = "\
# How we run it.

# The server.
[[run]]
name = \"Serve\" # shown in the title bar
command = 'cargo run' # not make
port = 80
cwd = \"${projectRoot}\"
[run.env]
A = \"1\" # one
B = \"2\"

# Everything.
[[run]]
command = \"cargo test\"
name = \"Tests\"
kind = \"test\"
env = { C = \"3\" }

[other] # ours
x = [ 1,
  2 ]
# The end.
";

    fn configs() -> Vec<RunConfig> {
        parse_toml(FILE).unwrap().configs
    }

    #[test]
    fn nothing_changes_without_a_change() {
        assert_eq!(edit(FILE, &configs()).unwrap(), FILE);
        let windows = FILE.replace('\n', "\r\n");
        assert_eq!(edit(&windows, &configs()).unwrap(), windows);
    }

    #[test]
    fn only_what_was_edited_is_written() {
        let mut edited = configs();
        // The editor gives no id to what it has edited.
        edited[0].id.clear();
        edited[0].command = "cargo run --release".into();
        edited[0].cwd = None;
        edited[0].pre_launch = Some("cargo check".into());
        edited[0].env = vec![("B".into(), "3".into()), ("D".into(), "4".into())];
        edited[1].env[0].1 = "5".into();
        edited[1].command = "cargo".into();
        edited[1].args = vec!["test".into(), "a b".into()];
        let expected = FILE
            .replace("'cargo run'", "\"cargo run --release\"")
            .replace(
                "cwd = \"${projectRoot}\"\n",
                "pre_launch = \"cargo check\"\n",
            )
            .replace("\"cargo test\"", "\"cargo\"")
            .replace("A = \"1\" # one\nB = \"2\"", "B = \"3\"\nD = \"4\"")
            .replace(
                "env = { C = \"3\" }",
                "env = { C = \"5\" }\nargs = [\"test\", \"a b\"]",
            );
        assert_eq!(edit(FILE, &edited).unwrap(), expected);
        assert_eq!(parse_toml(&expected).unwrap().configs[1], edited[1]);
    }

    #[test]
    fn how_an_entry_is_debugged_is_written_with_it() {
        let mut edited = configs();
        edited[0].debug = Some(RunDebug {
            adapter: Some("delve".into()),
            arguments: Some(serde_json::json!({
                "env": { "E": "1" },
                "pathMappings": [{ "localRoot": "a" }, { "localRoot": "b", "more": { "c": 1 } }],
                "stopOnEntry": true,
            })),
            ..RunDebug::default()
        });
        let text = edit(FILE, &edited).unwrap();
        let written = parse_toml(&text).unwrap().configs;
        assert_eq!(written[0].debug, edited[0].debug, "{text}");
        assert_eq!(written[1], edited[1]);
        assert!(text.contains("# shown in the title bar") && text.contains("[other] # ours"));

        // Another field of the entry changes, and what was written about debugging stays as it was.
        let kept = text.replace("adapter = ", "# Ours.\nadapter = ");
        edited[0].cwd = None;
        assert!(
            edit(&kept, &edited)
                .unwrap()
                .contains("# Ours.\nadapter = ")
        );

        edited[0].debug = None;
        let none = edit(&kept, &edited).unwrap();
        assert!(
            !none.contains("debug") && !none.contains("adapter"),
            "{none}"
        );
        assert_eq!(parse_toml(&none).unwrap().configs[0].env, edited[0].env);
    }

    #[test]
    fn an_entry_is_added_after_the_others_and_leaves_with_its_comment() {
        let mut more = configs();
        let mut new = RunConfig::new_project("", "New");
        new.command = "make".into();
        new.env = vec![("E".into(), "6".into())];
        more.push(new.clone());
        let text = edit(FILE, &more).unwrap();
        let place = text.find("name = \"New\"").unwrap();
        assert!(text.find("C = \"3\"").unwrap() < place && place < text.find("[other]").unwrap());
        assert_eq!(parse_toml(&text).unwrap().configs[2].env, new.env);

        let last = edit(FILE, &configs()[1..]).unwrap();
        assert!(
            last.trim_start().starts_with("# How we run it.\n"),
            "{last}"
        );
        assert!(last.contains("\n\n# Everything.\n[[run]]\n") && !last.contains("server"));
        assert!(last.ends_with("  2 ]\n# The end.\n"));

        let none = edit(FILE, &[]).unwrap();
        assert!(none.contains("# How we run it.") && none.contains("[other] # ours"));
        assert!(parse_toml(&none).unwrap().configs.is_empty());
        let first = edit("# Only a comment.\n", &[new]).unwrap();
        assert!(
            first.contains("# Only a comment.\n") && first.contains("[[run]]"),
            "{first}"
        );
    }

    #[test]
    fn entries_written_in_one_list_are_read_too() {
        let raw = "run = [{ name = \"A\", command = \"a\", x = 1 }]\n";
        let mut configs = parse_toml(raw).unwrap().configs;
        configs[0].name = "B".into();
        let text = edit(raw, &configs).unwrap();
        assert!(
            text.contains("name = \"B\"") && text.contains("x = 1"),
            "{text}"
        );
        assert!(edit("[[run", &configs).is_err());
    }
}
