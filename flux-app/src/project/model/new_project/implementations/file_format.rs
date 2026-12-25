use std::fmt::Write as _;

use crate::project::model::new_project::FileFormat;

impl FileFormat {
    pub fn of(path: &str) -> FileFormat {
        match path.rsplit_once('.').map(|(_, extension)| extension) {
            Some("html") => FileFormat::Html,
            Some("json" | "js" | "ts" | "tsx" | "vue" | "py") => FileFormat::Script,
            Some("toml") => FileFormat::Toml,
            _ => FileFormat::Plain,
        }
    }

    /// `value` as it stands in a file of this format, and read back is the same text.
    pub fn escape(self, value: &str) -> String {
        let mut escaped = String::with_capacity(value.len());
        for c in value.chars() {
            match (self, c) {
                (FileFormat::Html, '&') => escaped.push_str("&amp;"),
                (FileFormat::Html, '<') => escaped.push_str("&lt;"),
                (FileFormat::Html, '>') => escaped.push_str("&gt;"),
                (FileFormat::Html, '"') => escaped.push_str("&quot;"),
                (FileFormat::Script | FileFormat::Toml, '"' | '\\') => {
                    escaped.push('\\');
                    escaped.push(c);
                }
                // `</script>` would end the script of a Vue component; the two separators end a
                // line in old JavaScript.
                (FileFormat::Script, '<' | '\u{2028}' | '\u{2029}') => push_code(&mut escaped, c),
                (FileFormat::Script | FileFormat::Toml, c) if c.is_control() => {
                    push_code(&mut escaped, c)
                }
                _ => escaped.push(c),
            }
        }
        escaped
    }
}

/// `\u003C`: JSON, JavaScript, Python and TOML all read it.
fn push_code(text: &mut String, c: char) {
    // Writing to a `String` doesn't fail.
    let _ = write!(text, "\\u{:04X}", u32::from(c));
}

#[cfg(test)]
mod tests {
    use super::*;

    const NAME: &str = "Мой \"проект\" <b>&</script> \\ \u{1F980}\u{2028}\u{7}";

    #[test]
    fn a_name_reads_back_from_json_and_toml() {
        let json = format!("\"{}\"", FileFormat::Script.escape(NAME));
        assert_eq!(serde_json::from_str::<String>(&json).unwrap(), NAME);
        let toml = format!("name = \"{}\"", FileFormat::Toml.escape(NAME));
        let read: toml::Table = toml::from_str(&toml).unwrap();
        assert_eq!(read["name"].as_str(), Some(NAME));
    }

    #[test]
    fn a_name_is_no_markup() {
        assert_eq!(
            FileFormat::Html.escape("<b>&\"Имя\""),
            "&lt;b&gt;&amp;&quot;Имя&quot;"
        );
        assert!(!FileFormat::of("src/App.vue").escape(NAME).contains('<'));
    }

    #[test]
    fn formats_by_path() {
        assert_eq!(FileFormat::of("index.html"), FileFormat::Html);
        assert_eq!(FileFormat::of("src/App.tsx"), FileFormat::Script);
        assert_eq!(FileFormat::of("app/main.py"), FileFormat::Script);
        assert_eq!(FileFormat::of("Cargo.toml"), FileFormat::Toml);
        assert_eq!(FileFormat::of("go.mod"), FileFormat::Plain);
        assert_eq!(FileFormat::of(".gitignore"), FileFormat::Plain);
    }
}
