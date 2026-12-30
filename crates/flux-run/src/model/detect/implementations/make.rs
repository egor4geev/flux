use std::path::Path;

use super::target::{safe_name, target};
use crate::RunConfig;
use crate::RunLanguage::*;
use crate::model::manifests::{MAKEFILES, make_kind, make_rules, read};

pub(super) fn make(root: &Path, out: &mut Vec<RunConfig>) {
    let Some((label, text)) = MAKEFILES
        .iter()
        .find_map(|name| Some((*name, read(root, name)?)))
    else {
        return;
    };
    let priority = [
        "run", "dev", "start", "build", "test", "check", "lint", "clean",
    ];
    // The files it makes (`main.o`) are rarely asked for by name.
    let mut names: Vec<_> = make_rules(&text)
        .into_iter()
        .map(|rule| rule.name)
        .filter(|name| safe_name(name) && !name.contains('.'))
        .collect();
    names.sort_by_key(|name| {
        let place = priority.iter().position(|first| first == name);
        (place.unwrap_or(priority.len()), name.clone())
    });
    for name in names.into_iter().take(8) {
        out.push(target(
            Make,
            label,
            &format!("Make: {name}"),
            make_kind(&name),
            &format!("make {name}"),
        ))
    }
}
