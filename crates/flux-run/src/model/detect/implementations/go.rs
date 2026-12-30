use std::path::Path;

use super::target::{safe_name, target};
use crate::RunConfig;
use crate::RunKind::*;
use crate::RunLanguage::*;
use crate::model::manifests::{children, dirs};

pub(super) fn go(root: &Path, out: &mut Vec<RunConfig>) {
    let label = "go.mod";
    if !root.join(label).is_file() {
        return;
    }
    if root.join("main.go").is_file() {
        out.push(target(Go, label, "Go: main", App, "go run ."))
    }
    for path in dirs(&root.join("cmd"))
        .into_iter()
        .filter(|p| children(p).any(|f| f.extension().is_some_and(|e| e == "go") && f.is_file()))
        .take(6)
    {
        if let Some(name) = path
            .file_name()
            .and_then(|s| s.to_str())
            .filter(|n| safe_name(n))
        {
            out.push(target(
                Go,
                label,
                &format!("Go: {name}"),
                App,
                &format!("go run ./cmd/{name}"),
            ))
        }
    }
    out.push(target(Go, label, "Go: test", Test, "go test ./..."))
}
