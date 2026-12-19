use crate::i18n::{lang_code, tr};
use flux_plugin::catalog::{Category, IndexEntry};

// --- The Marketplace ---

pub(in crate::plugins) fn category_label(category: Option<Category>) -> &'static str {
    match category {
        None => tr("All"),
        Some(Category::Languages) => tr("Languages"),
        Some(Category::Themes) => tr("Themes"),
        Some(Category::Icons) => tr("Icons"),
        Some(Category::Tools) => tr("Tools"),
    }
}

/// Whether the search finds a published plugin: its name, id, description (as shown or in
/// English), authors, languages.
pub(in crate::plugins::model::catalog) fn matches(entry: &IndexEntry, query: &str) -> bool {
    let language = lang_code();
    let shown = format!(
        "{} {}",
        entry.translate(language, &entry.name),
        entry.translate(language, &entry.description)
    );
    if shown.to_lowercase().contains(query) {
        return true;
    }
    let languages = entry
        .languages
        .iter()
        .map(|language| language.name.clone())
        .collect::<Vec<_>>()
        .join(" ");
    [
        entry.name.as_str(),
        entry.id.as_str(),
        entry.description.as_str(),
        &entry.authors.join(" "),
        &languages,
    ]
    .iter()
    .any(|text| text.to_lowercase().contains(query))
}

/// A README as the plugin's page shows it, under its name and description: without a first
/// heading that is the name, and without a first paragraph that is the description.
pub(in crate::plugins) fn readme_body(readme: &str, name: &str, description: &str) -> String {
    let mut rest = readme.trim_start();
    if let Some(heading) = rest.strip_prefix("# ") {
        let (title, after) = heading.split_once('\n').unwrap_or((heading, ""));
        if title.trim().eq_ignore_ascii_case(name.trim()) {
            rest = after.trim_start();
        }
    }
    let (first, after) = rest.split_once("\n\n").unwrap_or((rest, ""));
    let flat = |text: &str| text.split_whitespace().collect::<Vec<_>>().join(" ");
    if !description.trim().is_empty() && flat(first) == flat(description) {
        rest = after.trim_start();
    }
    rest.to_string()
}

/// "1.4 MB", "820 KB".
pub(in crate::plugins) fn size_label(bytes: u64) -> String {
    match bytes {
        0..1024 => format!("{bytes} B"),
        1024..1_048_576 => format!("{:.0} KB", bytes as f64 / 1024.),
        _ => format!("{:.1} MB", bytes as f64 / 1_048_576.),
    }
}

/// Formats the repository link on the window thread for the details page.
pub(in crate::plugins) fn repository_label(repository: &str) -> String {
    repository
        .trim_start_matches("https://")
        .trim_start_matches("http://")
        .to_string()
}

/// Joins language names on the window thread for the overview.
pub(in crate::plugins) fn language_names(entry: &IndexEntry) -> String {
    entry
        .languages
        .iter()
        .map(|language| language.name.clone())
        .collect::<Vec<_>>()
        .join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use flux_plugin::catalog;

    #[test]
    fn the_readme_skips_the_name_and_the_description_shown_above_it() {
        let readme = "# YAML\n\nYAML: highlighting and\nthe server.\n\n## Files\n\n- `*.yaml`\n";
        assert_eq!(
            readme_body(readme, "YAML", "YAML: highlighting and the server."),
            "## Files\n\n- `*.yaml`\n"
        );
        assert_eq!(
            readme_body("# Other\n\nText.", "YAML", "YAML."),
            "# Other\n\nText."
        );
        assert_eq!(readme_body("Just text.", "YAML", ""), "Just text.");
    }

    #[test]
    fn sizes_read_as_people_say_them() {
        assert_eq!(size_label(512), "512 B");
        assert_eq!(size_label(820 * 1024), "820 KB");
        assert_eq!(size_label(1_468_006), "1.4 MB");
    }

    #[test]
    fn search_looks_in_names_ids_descriptions_authors_and_languages() {
        let entry = IndexEntry {
            id: "flux.rust".into(),
            name: "Rust".into(),
            version: "0.1.0".into(),
            api: flux_plugin::API_VERSION.into(),
            description: "Highlighting and rust-analyzer.".into(),
            authors: vec!["Egor Ageev".into()],
            repository: None,
            categories: vec![Category::Languages],
            manifest: String::new(),
            download: String::new(),
            sha256: String::new(),
            size: 0,
            icon_svg: None,
            readme: None,
            languages: vec![catalog::IndexLanguage {
                id: "rust".into(),
                name: "Rust".into(),
                extensions: vec!["rs".into()],
                file_names: Vec::new(),
                file_patterns: Vec::new(),
            }],
            themes: Vec::new(),
            icon_themes: Vec::new(),
            updated: None,
            locales: Default::default(),
        };
        for query in ["rust", "analyzer", "egor", "flux.rust"] {
            assert!(matches(&entry, query), "{query}");
        }
        assert!(!matches(&entry, "python"));
    }

    #[test]
    fn repository_labels_drop_web_schemes_only() {
        assert_eq!(repository_label("https://example.org/a"), "example.org/a");
        assert_eq!(repository_label("http://example.org/b"), "example.org/b");
        assert_eq!(
            repository_label("git://example.org/c"),
            "git://example.org/c"
        );
    }
}
