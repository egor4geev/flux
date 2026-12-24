use std::collections::HashSet;

use crate::project::model::new_project::{FileFormat, PlanError, Preset, ProjectFile};

/// The files of a project called `name`, in the order they are shown and written. `identifier` is
/// one its kind accepts; a preset without an identifier has no place for it.
pub(crate) fn plan(
    preset: &Preset,
    name: &str,
    identifier: &str,
) -> Result<Vec<ProjectFile>, PlanError> {
    let krate = identifier.replace('-', "_");
    let values = [
        ("{{name}}", name),
        ("{{package}}", identifier),
        ("{{crate}}", krate.as_str()),
    ];
    let mut texts: Vec<(&str, String)> = preset
        .files
        .iter()
        // Flux built from a checkout with Windows' line ends writes the same files.
        .map(|(path, text)| (*path, text.replace("\r\n", "\n")))
        .collect();
    for change in &preset.replacements {
        let text = texts
            .iter_mut()
            .find(|(path, _)| *path == change.file)
            .map(|(_, text)| text)
            .filter(|text| text.matches(&change.from).count() == 1)
            .ok_or_else(|| PlanError::Replacement(change.file.clone()))?;
        *text = text.replace(&change.from, &change.to);
    }
    let files: Vec<ProjectFile> = texts
        .into_iter()
        .map(|(path, text)| ProjectFile {
            path: path.to_string(),
            text: fill(&text, &values, FileFormat::of(path)),
        })
        .collect();
    check_paths(&files)?;
    Ok(files)
}

/// One pass over the text: a name with `{{package}}` in it goes in as it is.
fn fill(text: &str, values: &[(&str, &str)], format: FileFormat) -> String {
    let mut filled = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(open) = rest.find("{{") {
        filled.push_str(&rest[..open]);
        rest = &rest[open..];
        match values.iter().find(|(mark, _)| rest.starts_with(mark)) {
            Some((mark, value)) => {
                filled.push_str(&format.escape(value));
                rest = &rest[mark.len()..];
            }
            // The template's own braces: Vue's `{{ title }}`.
            None => {
                filled.push_str("{{");
                rest = &rest[2..];
            }
        }
    }
    filled.push_str(rest);
    filled
}

/// Every path stays inside the project, and no two are one on a file system that doesn't tell the
/// case; a file isn't a folder of another one.
fn check_paths(files: &[ProjectFile]) -> Result<(), PlanError> {
    let mut seen = HashSet::new();
    let mut folders = HashSet::new();
    for file in files {
        let path = &file.path;
        let inside = path
            .split('/')
            .all(|part| !matches!(part, "" | "." | "..") && !part.contains(['\\', ':', '\0']));
        if !inside {
            return Err(PlanError::Path(path.clone()));
        }
        let key = path.to_lowercase();
        folders.extend(key.match_indices('/').map(|(at, _)| key[..at].to_string()));
        if !seen.insert(key) {
            return Err(PlanError::Repeated(path.clone()));
        }
    }
    match seen.intersection(&folders).next() {
        Some(path) => Err(PlanError::Repeated(path.clone())),
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::model::new_project::presets;

    fn preset(id: &str) -> &'static Preset {
        presets().iter().find(|preset| preset.id == id).unwrap()
    }

    fn planned(id: &str, name: &str) -> Vec<ProjectFile> {
        let preset = preset(id);
        let identifier = preset.identifier.map(|kind| kind.suggest(name));
        plan(preset, name, &identifier.unwrap_or_default()).unwrap()
    }

    fn text<'a>(files: &'a [ProjectFile], path: &str) -> &'a str {
        &files.iter().find(|file| file.path == path).unwrap().text
    }

    /// Not a name the form takes, on purpose: the files don't lean on its check.
    const WILD: &str = "Мой \"<b>&{{package}}</script>\\";

    #[test]
    fn every_preset_fills_in_whole() {
        for preset in presets() {
            let files = planned(&preset.id, "Мой проект");
            assert_eq!(files.is_empty(), preset.id == "blank");
            for file in &files {
                for mark in ["{{name}}", "{{package}}", "{{crate}}"] {
                    assert!(!file.text.contains(mark), "{}: {}", preset.id, file.path);
                }
            }
            if let Some(entry) = &preset.entry {
                assert!(files.iter().any(|file| file.path == *entry));
            }
        }
    }

    #[test]
    fn a_wild_name_leaves_the_manifests_readable() {
        for id in ["react-ts", "vue-ts"] {
            let files = planned(id, WILD);
            for path in ["package.json", "tsconfig.json"] {
                serde_json::from_str::<serde_json::Value>(text(&files, path)).unwrap();
            }
        }
        for id in ["rust-cli", "rust-lib", "flux-plugin"] {
            toml::from_str::<toml::Table>(text(&planned(id, WILD), "Cargo.toml")).unwrap();
        }
        let page = planned("static-site", WILD);
        assert!(
            text(&page, "index.html")
                .contains("<h1>Мой &quot;&lt;b&gt;&amp;{{package}}&lt;/script&gt;\\</h1>")
        );
        let vue = planned("vue-ts", WILD);
        let title = text(&vue, "src/App.vue").lines().nth(1).unwrap();
        let literal = title
            .strip_prefix("const title = ")
            .and_then(|rest| rest.strip_suffix(';'))
            .unwrap();
        assert_eq!(serde_json::from_str::<String>(literal).unwrap(), WILD);
        assert!(text(&vue, "src/App.vue").contains("{{ title }}"));
    }

    #[test]
    fn the_plugin_is_the_template_under_its_own_name() {
        let files = planned("flux-plugin", "Мой плагин");
        let manifest = flux_plugin::manifest::Manifest::parse(text(&files, "flux-plugin.toml"));
        let manifest = manifest.unwrap();
        assert_eq!(manifest.id, "example.moy-plagin");
        assert_eq!(manifest.name, "Мой плагин");
        let cargo: toml::Table = toml::from_str(text(&files, "Cargo.toml")).unwrap();
        assert_eq!(cargo["package"]["name"].as_str(), Some("moy-plagin"));
        let sdk = &cargo["dependencies"]["flux-plugin-api"];
        assert!(sdk.get("path").is_none(), "a path of Flux's repository");
        assert!(sdk["tag"].as_str().unwrap().starts_with('v'));
        // Cargo names the component after the package, with underscores.
        assert!(text(&files, "flux-plugin.toml").contains("release/moy_plagin.wasm"));
        // The rest is the template as it is.
        let template = include_str!("../../../../../../templates/plugin/src/lib.rs");
        assert_eq!(text(&files, "src/lib.rs"), template.replace("\r\n", "\n"));
    }

    #[test]
    fn a_replacement_with_nothing_to_replace_is_an_error() {
        let mut changed = preset("flux-plugin").clone();
        changed.replacements[0].from = "no such line".into();
        assert_eq!(
            plan(&changed, "a", "a"),
            Err(PlanError::Replacement("Cargo.toml".into()))
        );
    }

    #[test]
    fn paths_stay_inside_the_project() {
        let file = |path: &str| ProjectFile {
            path: path.into(),
            text: String::new(),
        };
        for path in [
            "/etc/a",
            "../a",
            "a/../../b",
            "a//b",
            "C:/a",
            "a\\b",
            "",
            "./a",
        ] {
            let checked = check_paths(&[file(path)]);
            assert_eq!(checked, Err(PlanError::Path(path.into())), "{path:?}");
        }
        for (one, other) in [("src/App.tsx", "SRC/app.tsx"), ("Read", "read/me")] {
            let checked = check_paths(&[file(one), file(other)]);
            assert!(matches!(checked, Err(PlanError::Repeated(_))));
        }
        assert_eq!(check_paths(&[file("a/b"), file("a/c"), file("ab")]), Ok(()));
    }
}
