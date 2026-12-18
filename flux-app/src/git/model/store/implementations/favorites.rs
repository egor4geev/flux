use std::path::{Path, PathBuf};

use crate::git::model::store::Favorites;

const DEFAULT_FAVORITES: [&str; 4] = ["main", "master", "origin/main", "origin/master"];

impl Favorites {
    pub(in crate::git::model::store) fn load() -> Self {
        let explicit = std::env::var_os("FLUX_GIT_FAVORITES_FILE").filter(|file| !file.is_empty());
        let path = match explicit {
            Some(file) => Some(PathBuf::from(file)),
            None if std::env::var_os("FLUX_SCENARIO").is_some() => None,
            None => flux_platform::paths::support_dir().map(|dir| dir.join("git-favorites.json")),
        };
        let by_repo = path
            .as_deref()
            .and_then(|path| std::fs::read_to_string(path).ok())
            .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok())
            .and_then(|value| value.as_object().cloned())
            .map(|repos| {
                repos
                    .into_iter()
                    .map(|(repo, names)| {
                        let names = names
                            .as_array()
                            .map(|names| {
                                names
                                    .iter()
                                    .filter_map(|name| name.as_str().map(str::to_string))
                                    .collect()
                            })
                            .unwrap_or_default();
                        (repo, names)
                    })
                    .collect()
            })
            .unwrap_or_default();
        Self { by_repo, path }
    }

    pub(in crate::git::model::store) fn contains(&self, repo: &Path, name: &str) -> bool {
        match self.by_repo.get(&repo.to_string_lossy().into_owned()) {
            Some(names) => names.iter().any(|favorite| favorite == name),
            None => DEFAULT_FAVORITES.contains(&name),
        }
    }

    pub(in crate::git::model::store) fn toggle(&mut self, repo: &Path, name: &str) {
        let key = repo.to_string_lossy().into_owned();
        let names = self.by_repo.entry(key).or_insert_with(|| {
            DEFAULT_FAVORITES
                .iter()
                .map(|name| name.to_string())
                .collect()
        });
        match names.iter().position(|favorite| favorite == name) {
            Some(at) => {
                names.remove(at);
            }
            None => names.push(name.to_string()),
        }
        self.save();
    }

    fn save(&self) {
        let Some(path) = &self.path else {
            return;
        };
        let value = serde_json::Value::Object(
            self.by_repo
                .iter()
                .map(|(repo, names)| (repo.clone(), serde_json::json!(names)))
                .collect(),
        );
        let text = serde_json::to_string_pretty(&value).unwrap_or_default() + "\n";
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).ok();
        }
        let temp = path.with_extension("json.flux-tmp");
        if std::fs::write(&temp, text).is_ok() && std::fs::rename(&temp, path).is_err() {
            std::fs::remove_file(&temp).ok();
        }
    }
}
