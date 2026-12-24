use std::sync::LazyLock;

use crate::project::model::new_project::{EMBEDDED, Preset};

/// The presets, in the order of the list: a group's ones stand together.
pub(crate) fn presets() -> &'static [Preset] {
    static PRESETS: LazyLock<Vec<Preset>> = LazyLock::new(|| {
        EMBEDDED
            .iter()
            .filter_map(
                |(manifest, files)| match toml::from_str::<Preset>(manifest) {
                    Ok(preset) => Some(Preset { files, ..preset }),
                    // Flux's own file, and the tests read them all.
                    Err(error) => {
                        log::error!("a project preset: {error}");
                        None
                    }
                },
            )
            .collect()
    });
    &PRESETS
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::path::{Path, PathBuf};

    use super::*;
    use crate::project::model::new_project::{Badge, IdentifierKind};

    fn templates() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../templates")
    }

    fn files_of(dir: &Path, skip: &[&str]) -> BTreeSet<String> {
        let mut found = BTreeSet::new();
        let mut folders = vec![dir.to_path_buf()];
        while let Some(folder) = folders.pop() {
            for entry in std::fs::read_dir(folder).unwrap() {
                let path = entry.unwrap().path();
                let name = path.file_name().unwrap().to_str().unwrap().to_string();
                if skip.contains(&name.as_str()) {
                    continue;
                }
                if path.is_dir() {
                    folders.push(path);
                } else {
                    let relative = path.strip_prefix(dir).unwrap().to_str().unwrap();
                    found.insert(relative.replace('\\', "/"));
                }
            }
        }
        found
    }

    #[test]
    fn the_catalog_has_the_nine_presets() {
        let ids: Vec<&str> = presets().iter().map(|preset| preset.id.as_str()).collect();
        assert_eq!(
            ids,
            [
                "blank",
                "react-ts",
                "vue-ts",
                "static-site",
                "python-fastapi",
                "go-http",
                "rust-cli",
                "rust-lib",
                "flux-plugin",
            ]
        );
    }

    #[test]
    fn every_file_of_the_folders_is_built_in() {
        let on_disk: BTreeSet<String> = std::fs::read_dir(templates().join("projects"))
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .filter(|path| path.is_dir())
            .map(|path| path.file_name().unwrap().to_str().unwrap().to_string())
            .collect();
        let known: BTreeSet<String> = presets().iter().map(|preset| preset.id.clone()).collect();
        assert_eq!(on_disk, known);
        for preset in presets() {
            let dir = templates().join("projects").join(&preset.id);
            let mut there: BTreeSet<String> = files_of(&dir, &["preset.toml"])
                .into_iter()
                // Under its own name it would hide files of Flux's repository from Git.
                .map(|path| path.replace("gitignore", ".gitignore"))
                .collect();
            if preset.identifier == Some(IdentifierKind::Plugin) {
                // The plugin's preset has no copy of the template: a file added to the template or
                // gone from it shows here.
                there.extend(files_of(
                    &templates().join("plugin"),
                    &["Cargo.lock", "target"],
                ));
            }
            let built: BTreeSet<String> = preset
                .files
                .iter()
                .map(|(path, _)| path.to_string())
                .collect();
            assert_eq!(there, built, "{}", preset.id);
        }
    }

    #[test]
    fn a_preset_has_a_badge_and_what_to_do_next() {
        for preset in presets() {
            match preset.badge() {
                Badge::Icon(_) => {}
                Badge::Letters(text) => {
                    assert!(text.chars().count() <= 3, "{}", preset.id);
                    assert!(!text.starts_with("icon"), "{}: no such icon", preset.id);
                }
            }
            let next = !preset.steps().is_empty() || preset.hint.is_some();
            assert_eq!(next, preset.id != "blank", "{}", preset.id);
            assert_eq!(preset.entry.is_some(), preset.id != "blank");
        }
    }
}
