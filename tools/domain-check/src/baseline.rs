//! The baseline (`tools/domain-check/baseline.txt`): what doesn't follow the rules yet. Entries may
//! only go away — a file that takes the layer structure, a reference against the order that goes.

use std::collections::BTreeSet;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Entry {
    /// A file not yet in the layer structure (any of the layout rules).
    Layout(String),
    /// A reference against the order: domain `from` uses `item` of domain `to`, which is above it.
    Up {
        from: String,
        to: String,
        item: String,
    },
}

pub fn parse(text: &str) -> Result<BTreeSet<Entry>, String> {
    let mut entries = BTreeSet::new();
    for (index, line) in text.lines().enumerate() {
        if line.trim().is_empty() || line.starts_with('#') {
            continue;
        }
        let entry = match line.split('\t').collect::<Vec<_>>().as_slice() {
            ["layout", path] => Entry::Layout(path.to_string()),
            ["up", from, to, item] => Entry::Up {
                from: from.to_string(),
                to: to.to_string(),
                item: item.to_string(),
            },
            _ => {
                return Err(format!(
                    "line {}: expected `layout<TAB>PATH` or `up<TAB>FROM<TAB>TO<TAB>ITEM`",
                    index + 1
                ));
            }
        };
        entries.insert(entry);
    }
    Ok(entries)
}

pub fn format(entries: &BTreeSet<Entry>, header: &str) -> String {
    let mut text = header.to_string();
    for entry in entries {
        match entry {
            Entry::Layout(path) => text.push_str(&format!("layout\t{path}\n")),
            Entry::Up { from, to, item } => text.push_str(&format!("up\t{from}\t{to}\t{item}\n")),
        }
    }
    text
}

#[derive(Clone, Debug, Default)]
pub struct Moves {
    /// `OLD=NEW`: a file — or, both ending in `/`, a folder — moved; its entries move with it.
    pub files: Vec<(String, String)>,
    /// `OLD=NEW`: an item used against the order was renamed; its entries keep their place.
    pub items: Vec<(String, String)>,
}

/// The baseline with the moves applied; a move that matches nothing is an error.
pub fn apply(baseline: &BTreeSet<Entry>, moves: &Moves) -> Result<BTreeSet<Entry>, String> {
    let mut entries = baseline.clone();
    for (old, new) in &moves.files {
        let mut moved = false;
        entries = entries
            .into_iter()
            .map(|entry| match entry {
                Entry::Layout(path) => {
                    let renamed = if old.ends_with('/') {
                        path.strip_prefix(old.as_str())
                            .map(|rest| format!("{new}{rest}"))
                    } else {
                        (path == *old).then(|| new.clone())
                    };
                    moved |= renamed.is_some();
                    Entry::Layout(renamed.unwrap_or(path))
                }
                other => other,
            })
            .collect();
        if !moved {
            return Err(format!(
                "--move-file {old}={new}: the baseline has no {old}"
            ));
        }
    }
    for (old, new) in &moves.items {
        let mut renamed = false;
        entries = entries
            .into_iter()
            .map(|entry| match entry {
                Entry::Up { from, to, item } if item == *old => {
                    renamed = true;
                    Entry::Up {
                        from,
                        to,
                        item: new.clone(),
                    }
                }
                other => other,
            })
            .collect();
        if !renamed {
            return Err(format!(
                "--rename {old}={new}: the baseline has no reference to {old}"
            ));
        }
    }
    Ok(entries)
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEXT: &str = "# header\nlayout\tcrates/flux-app/src/flows/run.rs\nlayout\tcrates/flux-app/src/git/log.rs\nup\tbase\teditor\tLineLayout\n";

    #[test]
    fn reads_and_writes_the_same_text() {
        let entries = parse(TEXT).unwrap();
        assert_eq!(entries.len(), 3);
        assert_eq!(format(&entries, "# header\n"), TEXT);
        assert!(parse("layout\ta\tb\n").is_err());
    }

    #[test]
    fn moves_files_folders_and_names() {
        let entries = parse(TEXT).unwrap();
        let moves = Moves {
            files: vec![
                (
                    "crates/flux-app/src/git/log.rs".into(),
                    "crates/flux-app/src/git/ui/log.rs".into(),
                ),
                (
                    "crates/flux-app/src/flows/".into(),
                    "crates/flux-app/src/flows/model/".into(),
                ),
            ],
            items: vec![("LineLayout".into(), "TextLayout".into())],
        };
        let moved: Vec<String> = format(&apply(&entries, &moves).unwrap(), "")
            .lines()
            .map(str::to_string)
            .collect();
        assert_eq!(
            moved,
            [
                "layout\tcrates/flux-app/src/flows/model/run.rs",
                "layout\tcrates/flux-app/src/git/ui/log.rs",
                "up\tbase\teditor\tTextLayout",
            ]
        );
        let missing = Moves {
            files: vec![("nope.rs".into(), "x.rs".into())],
            items: Vec::new(),
        };
        assert!(apply(&entries, &missing).is_err());
    }
}
