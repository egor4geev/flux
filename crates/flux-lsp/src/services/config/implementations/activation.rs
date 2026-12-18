use std::fs;
use std::path::Path;

use serde_json::Value;

#[cfg(doc)]
use crate::services::config::package_dir;
use crate::services::config::{Activation, dependency_matches};

impl Activation {
    /// Whether the project at `root` wants the server for a file whose nearest `package.json` is
    /// in `package_dir` ([`package_dir`]). Reads the folders and the `package.json`: cache it.
    pub fn applies(&self, root: &Path, package_dir: Option<&Path>) -> bool {
        if self.has_file(root) {
            return true;
        }
        package_dir
            .is_some_and(|dir| (dir != root && self.has_file(dir)) || self.has_dependency(dir))
    }

    /// One of [`Self::files`] is in `dir`.
    fn has_file(&self, dir: &Path) -> bool {
        if self.files.is_empty() {
            return false;
        }
        let Ok(entries) = fs::read_dir(dir) else {
            return false;
        };
        entries.filter_map(Result::ok).any(|entry| {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            self.files
                .iter()
                .any(|pattern| flux_platform::glob::glob_matches(pattern, &name))
        })
    }

    /// One of [`Self::dependencies`] is in `dir/package.json`.
    fn has_dependency(&self, dir: &Path) -> bool {
        if self.dependencies.is_empty() {
            return false;
        }
        let Some(package) = fs::read(dir.join("package.json"))
            .ok()
            .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
        else {
            return false;
        };
        ["dependencies", "devDependencies", "peerDependencies"]
            .iter()
            .filter_map(|section| package.get(section)?.as_object())
            .flat_map(|names| names.keys())
            .any(|name| {
                self.dependencies
                    .iter()
                    .any(|pattern| dependency_matches(pattern, name))
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures::server;
    use crate::services::config::package_dir;

    #[test]
    fn activation_by_config_files_and_dependencies() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let app = root.join("packages/app");
        let lib = root.join("packages/lib");
        fs::create_dir_all(app.join("src")).unwrap();
        fs::create_dir_all(lib.join("src")).unwrap();
        fs::write(
            app.join("package.json"),
            r#"{ "devDependencies": { "@tailwindcss/vite": "4.1.0" }, "dependencies": { "vue": "3" } }"#,
        )
        .unwrap();
        fs::write(
            lib.join("package.json"),
            r#"{ "dependencies": { "lodash": "4" } }"#,
        )
        .unwrap();
        let tailwind = Activation {
            files: vec!["tailwind.config.*".into()],
            dependencies: vec!["tailwindcss".into(), "@tailwindcss/*".into()],
        };
        let eslint = Activation {
            files: vec!["eslint.config.*".into(), ".eslintrc*".into()],
            dependencies: vec!["eslint".into()],
        };
        let app_file = app.join("src/App.vue");
        let lib_file = lib.join("src/index.ts");
        assert_eq!(package_dir(root, &app_file), Some(app.clone()));
        assert_eq!(package_dir(root, &lib_file), Some(lib.clone()));
        assert_eq!(package_dir(root, &root.join("x.ts")), None);
        // A dependency of the nearest package.json.
        assert!(tailwind.applies(root, Some(&app)));
        assert!(!tailwind.applies(root, Some(&lib)));
        assert!(!eslint.applies(root, Some(&app)));
        // A config file in the package's folder, in any case of the pattern's letters.
        fs::write(lib.join("Tailwind.config.ts"), "").unwrap();
        assert!(tailwind.applies(root, Some(&lib)));
        // A config file in the root serves every package.
        fs::write(root.join(".eslintrc.json"), "{}").unwrap();
        assert!(eslint.applies(root, Some(&lib)));
        assert!(eslint.applies(root, None));
        // A broken package.json is no dependency.
        fs::write(lib.join("package.json"), "{ not json").unwrap();
        let only_deps = Activation {
            files: Vec::new(),
            dependencies: vec!["lodash".into()],
        };
        assert!(!only_deps.applies(root, Some(&lib)));
        let mut config = server("tailwind", "tailwind", &[], &["vue"], &[]);
        assert!(config.activated(root, None), "without activation: always");
        config.activation = Some(tailwind);
        assert!(config.activated(root, Some(&app)));
        assert!(!config.activated(root, None));
        assert!(dependency_matches("@scope/*", "@scope/name"));
        assert!(!dependency_matches("@scope/*", "@other/name"));
        assert!(!dependency_matches("eslint", "eslint-plugin-vue"));
        assert!(!dependency_matches("*", "@scope/name"));
    }
}
