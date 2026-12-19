use crate::base::icons::FileIcon;
use crate::base::model::icon_themes::Entry;
use crate::base::theme::UiColors;

impl Entry {
    pub(in crate::base::model::icon_themes) fn icon(&self, ui: &UiColors) -> FileIcon {
        match self.color {
            Some(color) => FileIcon {
                source: self.source.clone(),
                color: color.resolve(ui),
                multicolor: false,
            },
            None => FileIcon {
                source: self.source.clone(),
                color: self.tint.map_or(ui.text_muted, |tint| tint.resolve(ui)),
                multicolor: true,
            },
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::base::icons::IconSource;
    use crate::base::model::icon_themes::{LanguageIcon, Rules, add_language_icon};

    #[test]
    fn a_name_pattern_wins_over_the_extension_and_the_longest_wins() {
        let entry = |icon: &str| Entry {
            source: IconSource::Asset(icon.to_string().into()),
            color: None,
            tint: None,
        };
        let language = |patterns: &[&str], extensions: &[&str]| LanguageIcon {
            plugin: "test.lang".into(),
            extensions: extensions.iter().map(|e| e.to_string()).collect(),
            file_names: Vec::new(),
            file_patterns: patterns.iter().map(|p| p.to_string()).collect(),
            icon: String::new(),
            color: None,
        };
        let mut rules = Rules::default();
        add_language_icon(&mut rules, &language(&[], &["html"]), entry("html"));
        add_language_icon(
            &mut rules,
            &language(&["*.component.html"], &[]),
            entry("angular"),
        );
        add_language_icon(
            &mut rules,
            &language(&[".env.*", "*.env"], &[]),
            entry("env"),
        );
        let icon = |name: &str| match &rules
            .by_name(name)
            .or_else(|| rules.extension(name))?
            .source
        {
            IconSource::Asset(path) => Some(path.to_string()),
            IconSource::Builtin(_) => None,
        };
        assert_eq!(icon("app.component.html").as_deref(), Some("angular"));
        assert_eq!(icon("index.html").as_deref(), Some("html"));
        assert_eq!(icon(".env.local").as_deref(), Some("env"));
        assert_eq!(icon("prod.env").as_deref(), Some("env"));
        assert_eq!(icon("readme.md"), None);
    }
}
