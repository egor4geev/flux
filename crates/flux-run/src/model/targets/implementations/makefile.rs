use std::path::Path;

use super::marking::marks;
use crate::api::{FileTargets, RunLanguage, TargetKind};
use crate::model::manifests::{MAKEFILES, make_kind, make_rules};
use crate::model::targets::{Command, Found};

pub(super) fn targets(_: &Path, path: &Path, file: &str, text: &str) -> Option<FileTargets> {
    let found = make_rules(text)
        .into_iter()
        .map(|rule| {
            let mut found = Found::new(TargetKind::Script, &rule.name, rule.line);
            found.end = rule.end;
            found
        })
        .collect();
    let (folder, name) = file.rsplit_once('/').unwrap_or(("", file));
    // `make` takes another file of the folder unless told.
    let has_other = MAKEFILES
        .iter()
        .filter(|other| !other.eq_ignore_ascii_case(name))
        .any(|other| path.with_file_name(other).is_file());
    let mut marks = marks(file, file, Vec::new(), found, |found| {
        let mut args = Vec::new();
        if has_other {
            args.extend(["-f".to_string(), name.to_string()]);
        }
        args.push(found.name.clone());
        Some(Command {
            language: RunLanguage::Make,
            folder: folder.to_string(),
            program: "make".into(),
            args,
            before: None,
        })
    });
    for target in &mut marks.targets {
        target.config.kind = make_kind(&target.name);
    }
    Some(marks)
}
