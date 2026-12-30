use std::path::Path;

use super::marking::marks;
use crate::api::{FileTargets, RunLanguage, TargetKind};
use crate::model::manifests::{package_manager, script_kind};
use crate::model::source::{Source, Syntax, unquote};
use crate::model::targets::{Command, Found};

pub(super) fn targets(root: &Path, path: &Path, file: &str, text: &str) -> Option<FileTargets> {
    // The scripts of an installed package are for those who make it.
    if file.split('/').any(|folder| folder == "node_modules") {
        return None;
    }
    let found = find(&Source::read(text, Syntax::JavaScript));
    let manager = package_manager(root, path.parent()?);
    let folder = file.rsplit_once('/').map_or("", |(folder, _)| folder);
    let mut marks = marks(file, file, Vec::new(), found, |script| {
        Some(Command {
            language: RunLanguage::JavaScript,
            folder: folder.to_string(),
            program: manager.into(),
            args: vec!["run".into(), script.name.clone()],
            before: None,
        })
    });
    for target in &mut marks.targets {
        target.config.kind = script_kind(&target.name);
    }
    Some(marks)
}

fn find(source: &Source<'_>) -> Vec<Found> {
    let mut found = Vec::new();
    if !source.is_sign(0, b'{') {
        return found;
    }
    let mut at = 1;
    while at < source.len() {
        if source.text(at) == "\"scripts\"" && source.are_signs(at + 1, ":{") {
            let end = source.close(at + 2);
            for key in at + 3..end {
                if source.is_text(key) && source.is_sign(key + 1, b':') && source.is_text(key + 2) {
                    let name = unquote(source.text(key), false);
                    if !name.is_empty() && !name.starts_with('-') {
                        found.push(Found::new(TargetKind::Script, &name, source.line(key)));
                    }
                }
            }
            return found;
        }
        at = match source.opens(at) {
            true => source.close(at) + 1,
            false => at + 1,
        };
    }
    found
}
