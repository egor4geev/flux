use std::path::Path;

use crate::services::config::ServerConfig;

/// Every config that serves `path`, the main server first (Python: pyright, then ruff for formatting
/// and linting): those that name the file exactly if any, otherwise those whose patterns match its
/// name, otherwise those for its extension (any case) — in the order of `configs`, the
/// [secondary](ServerConfig::secondary) ones after the others.
pub fn servers_for_path<'a>(configs: &'a [ServerConfig], path: &Path) -> Vec<&'a ServerConfig> {
    let mut servers = matching_servers(configs, path);
    // Stable: the order of `configs` within each kind.
    servers.sort_by_key(|config| config.secondary);
    servers
}

fn matching_servers<'a>(configs: &'a [ServerConfig], path: &Path) -> Vec<&'a ServerConfig> {
    let Some(file_name) = path.file_name().and_then(|name| name.to_str()) else {
        return Vec::new();
    };
    let by_name: Vec<&ServerConfig> = configs
        .iter()
        .filter(|config| config.file_names.iter().any(|name| name == file_name))
        .collect();
    if !by_name.is_empty() {
        return by_name;
    }
    // Then patterns, as languages pick a file's language: `app.component.html` is a template's,
    // not plain HTML's.
    let by_pattern: Vec<&ServerConfig> = configs
        .iter()
        .filter(|config| {
            config
                .file_patterns
                .iter()
                .any(|pattern| flux_platform::glob::glob_matches(pattern, file_name))
        })
        .collect();
    if !by_pattern.is_empty() {
        return by_pattern;
    }
    let Some(extension) = path
        .extension()
        .and_then(|extension| extension.to_str())
        .map(str::to_ascii_lowercase)
    else {
        return Vec::new();
    };
    configs
        .iter()
        .filter(|config| config.extensions.contains(&extension))
        .collect()
}

/// The main config that serves `path` — the first of [`servers_for_path`].
pub fn server_for_path<'a>(configs: &'a [ServerConfig], path: &Path) -> Option<&'a ServerConfig> {
    servers_for_path(configs, path).into_iter().next()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures::{default_servers, server};
    use std::collections::BTreeMap;

    #[test]
    fn servers_by_file_name_and_extension() {
        let configs = default_servers();
        let name = |path: &str| server_for_path(&configs, Path::new(path)).map(|c| c.name.as_str());
        assert_eq!(name("src/main.rs"), Some("rust-analyzer"));
        assert_eq!(name("MAIN.RS"), Some("rust-analyzer"));
        assert_eq!(name("app.tsx"), Some("typescript-language-server"));
        assert_eq!(name("Cargo.lock"), Some("taplo"));
        assert_eq!(name("Cargo.toml"), Some("taplo"));
        assert_eq!(name("dir/.bashrc"), Some("bash-language-server"));
        assert_eq!(name("notes.md"), Some("marksman"));
        assert_eq!(name("Makefile"), None);
        assert_eq!(name("image.png"), None);
    }

    #[test]
    fn python_has_two_servers_and_the_main_one_comes_first() {
        let configs = default_servers();
        let names = |path: &str| -> Vec<&str> {
            servers_for_path(&configs, Path::new(path))
                .iter()
                .map(|c| c.name.as_str())
                .collect()
        };
        assert_eq!(names("app/main.py"), ["pyright", "ruff"]);
        assert_eq!(names("types.pyi"), ["pyright", "ruff"]);
        assert_eq!(names("script.pyw"), ["pyright"]);
        assert_eq!(names("lib.rs"), ["rust-analyzer"]);
        assert_eq!(names("Cargo.lock"), ["taplo"]);
        assert!(names("Makefile").is_empty());
        assert!(names("/").is_empty());
        let main = server_for_path(&configs, Path::new("main.py")).map(|c| c.name.as_str());
        assert_eq!(main, Some("pyright"));
    }

    #[test]
    fn every_built_in_server_can_be_installed() {
        for config in default_servers() {
            assert!(config.install.is_some(), "{}", config.name);
        }
    }

    #[test]
    fn a_file_name_pattern_picks_its_server_before_the_extension() {
        let server = |name: &str, extensions: &[&str], patterns: &[&str]| ServerConfig {
            name: name.into(),
            command: name.into(),
            args: Vec::new(),
            extensions: extensions.iter().map(|e| e.to_string()).collect(),
            file_names: Vec::new(),
            file_patterns: patterns.iter().map(|p| p.to_string()).collect(),
            initialization_options: None,
            settings: None,
            install: None,
            env: BTreeMap::new(),
            secondary: false,
            activation: None,
        };
        let configs = [
            server("html", &["html"], &[]),
            server("angular", &[], &["*.component.html"]),
        ];
        let names = |path: &str| {
            servers_for_path(&configs, Path::new(path))
                .iter()
                .map(|config| config.name.clone())
                .collect::<Vec<_>>()
        };
        assert_eq!(names("src/app/app.component.html"), ["angular"]);
        assert_eq!(names("src/index.html"), ["html"]);
    }

    #[test]
    fn a_secondary_server_is_never_the_main_one_while_there_is_another() {
        let mut eslint = server("eslint", "eslint", &[], &["vue", "ts"], &[]);
        eslint.secondary = true;
        let mut tailwind = server("tailwind", "tailwind", &[], &["vue"], &[]);
        tailwind.secondary = true;
        let vue = server("vue", "vue", &[], &["vue"], &[]);
        let configs = vec![eslint, tailwind, vue];
        let names = |path: &str| -> Vec<String> {
            servers_for_path(&configs, Path::new(path))
                .iter()
                .map(|config| config.name.clone())
                .collect()
        };
        assert_eq!(names("App.vue"), ["vue", "eslint", "tailwind"]);
        // Only secondary ones: the first is the main one.
        assert_eq!(names("main.ts"), ["eslint"]);
        assert_eq!(
            server_for_path(&configs, Path::new("App.vue")).map(|c| c.name.as_str()),
            Some("vue")
        );
    }
}
