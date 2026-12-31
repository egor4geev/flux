use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::model::launching::Artifact;

impl Artifact {
    /// Out of a line of `cargo build --message-format=json`; none for what isn't a program.
    pub(crate) fn of(message: &Value) -> Option<Self> {
        if message["reason"] != "compiler-artifact" {
            return None;
        }
        let path = |value: &Value| value.as_str().map(PathBuf::from);
        let target = &message["target"];
        let profile = &message["profile"];
        let test = profile["test"] == true;
        let kind = target["kind"][0].as_str()?;
        if !test && !["bin", "example", "test", "bench"].contains(&kind) {
            return None;
        }
        let nothing = [Value::Null, 0.into(), "none".into()];
        Some(Self {
            name: target["name"].as_str()?.to_string(),
            kind: kind.to_string(),
            source: path(&target["src_path"])?,
            manifest: path(&message["manifest_path"])?,
            program: path(&message["executable"])?,
            test,
            debuggable: !nothing.contains(&profile["debuginfo"]),
        })
    }

    /// The folder of its package.
    pub(crate) fn package(&self) -> &Path {
        self.manifest.parent().unwrap_or(&self.manifest)
    }

    /// As it is told from the others of its command: `orbit (src/lib.rs)`.
    pub(crate) fn title(&self) -> String {
        let source = self.source.strip_prefix(self.package());
        let source = source.unwrap_or(&self.source).to_string_lossy();
        match self.test {
            true => format!("{} ({})", self.name, source.replace('\\', "/")),
            false => self.name.clone(),
        }
    }

    /// How surely `file` is its code: it is the root file, or in the folder of it; the deeper that
    /// folder is, the surer. The files of a package outside of the folders of its targets are
    /// nobody's.
    fn owns(&self, file: &Path) -> Option<usize> {
        if self.source == file {
            return Some(usize::MAX);
        }
        // `tests/launch.rs` is alone in its folder; `tests/launch/main.rs` isn't.
        let entry = self.source.file_stem().and_then(|name| name.to_str());
        let alone = !matches!(entry, Some("main" | "lib"))
            && (self.source.parent()).is_some_and(|folder| folder != self.package().join("src"));
        if alone {
            return None;
        }
        let folder = self.source.parent()?;
        (file.starts_with(folder)).then(|| folder.components().count())
    }
}

/// The program meant when a command has built several: the one with a breakpoint in its code.
/// `files` — the files of the breakpoints. `Err` — none or several are, their names.
pub(crate) fn chosen_artifact<'a>(
    artifacts: &'a [Artifact],
    files: &[PathBuf],
) -> Result<&'a Artifact, Vec<String>> {
    if let [only] = artifacts {
        return Ok(only);
    }
    let mut found: Vec<&Artifact> = Vec::new();
    for file in files {
        let owners = artifacts.iter().filter_map(|it| Some((it.owns(file)?, it)));
        let best = owners.clone().map(|(depth, _)| depth).max();
        for (_, artifact) in owners.filter(|(depth, _)| Some(*depth) == best) {
            if !found.contains(&artifact) {
                found.push(artifact);
            }
        }
    }
    // The code of a library is in the programs around it as well, and it is itself in its tests.
    for less in ["bin", "lib"] {
        let is_less = |it: &&Artifact| match less {
            "lib" => !["bin", "test", "example", "bench"].contains(&it.kind.as_str()),
            kind => it.kind == kind && it.test,
        };
        if found.len() > 1 && !found.iter().all(is_less) {
            found.retain(|it| !is_less(it));
        }
    }
    match found.as_slice() {
        [one] => Ok(one),
        [] => Err(artifacts.iter().map(Artifact::title).collect()),
        several => Err(several.iter().map(|it| it.title()).collect()),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn built(package: &str, name: &str, kind: &str, source: &str, test: bool) -> Artifact {
        let message = json!({
            "reason": "compiler-artifact",
            "manifest_path": format!("/p/{package}/Cargo.toml"),
            "target": { "name": name, "kind": [kind], "src_path": format!("/p/{package}/{source}") },
            "profile": { "test": test, "debuginfo": 2 },
            "executable": format!("/p/target/debug/{name}"),
        });
        Artifact::of(&message).unwrap()
    }

    #[test]
    fn a_message_is_a_program_or_nothing() {
        let lib = json!({ "reason": "compiler-artifact", "manifest_path": "/p/Cargo.toml",
            "target": { "name": "a", "kind": ["lib"], "src_path": "/p/src/lib.rs" },
            "profile": { "test": false }, "executable": null });
        assert_eq!(Artifact::of(&lib), None);
        assert_eq!(Artifact::of(&json!({ "reason": "build-finished" })), None);
        let mut release = json!({ "reason": "compiler-artifact", "manifest_path": "/p/Cargo.toml",
            "target": { "name": "a", "kind": ["bin"], "src_path": "/p/src/main.rs" },
            "profile": { "test": false, "debuginfo": 0 }, "executable": "/p/target/release/a" });
        assert!(!Artifact::of(&release).unwrap().debuggable);
        release["profile"]["debuginfo"] = json!("line-tables-only");
        assert!(Artifact::of(&release).unwrap().debuggable);
    }

    #[test]
    fn a_breakpoint_tells_the_program() {
        let artifacts = [
            built("a", "a", "lib", "src/lib.rs", true),
            built("a", "a", "bin", "src/main.rs", true),
            built("a", "launch", "test", "tests/launch.rs", true),
            built("a", "tool", "bin", "src/bin/tool/main.rs", true),
            built("b", "b", "rlib", "src/lib.rs", true),
        ];
        let chosen = |files: &[&str]| {
            let files: Vec<PathBuf> = files.iter().map(PathBuf::from).collect();
            chosen_artifact(&artifacts, &files).map(Artifact::title)
        };
        for (files, title) in [
            (&["/p/a/src/parser.rs"][..], "a (src/lib.rs)"),
            (&["/p/a/src/main.rs"], "a (src/main.rs)"),
            (&["/p/a/tests/launch.rs"], "launch (tests/launch.rs)"),
            (
                &["/p/a/tests/launch.rs", "/p/a/src/parser.rs"],
                "launch (tests/launch.rs)",
            ),
            (
                &["/p/a/src/bin/tool/args.rs"],
                "tool (src/bin/tool/main.rs)",
            ),
            (&["/p/b/src/deep/x.rs"], "b (src/lib.rs)"),
        ] {
            assert_eq!(chosen(files).as_deref(), Ok(title), "{files:?}");
        }
        assert_eq!(chosen(&[]).unwrap_err().len(), 5);
        assert_eq!(chosen(&["/p/a/tests/common/mod.rs"]).unwrap_err().len(), 5);
        let two = chosen(&["/p/a/src/parser.rs", "/p/b/src/lib.rs"]);
        assert_eq!(two.unwrap_err(), ["a (src/lib.rs)", "b (src/lib.rs)"]);
    }
}
