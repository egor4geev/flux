use crate::i18n::tr;
use crate::icons::IconName;
use crate::model::markdown::{CalloutKind, TextColor};

impl CalloutKind {
    /// Parses a callout tag name (`note`, `tip`, `important`, `warning`, `caution`), ignoring case.
    pub fn parse(name: &str) -> Option<Self> {
        match name.to_ascii_lowercase().as_str() {
            "note" => Some(Self::Note),
            "tip" => Some(Self::Tip),
            "important" => Some(Self::Important),
            "warning" => Some(Self::Warning),
            "caution" => Some(Self::Caution),
            _ => None,
        }
    }

    /// Parses a callout header line (`[!note] Title` or `[!note]`), returning the kind and the
    /// remaining custom title text (trimmed, possibly empty).
    pub fn parse_header(line: &str) -> Option<(Self, &str)> {
        let rest = line.trim_start().strip_prefix("[!")?;
        let close = rest.find(']')?;
        let kind = Self::parse(&rest[..close])?;
        let after = &rest[close + 1..];
        if !after.is_empty() && !after.starts_with(char::is_whitespace) {
            return None;
        }
        Some((kind, after.trim()))
    }

    /// The icon shown at the top-left of the callout card.
    pub fn icon(self) -> IconName {
        match self {
            Self::Note => IconName::Info,
            Self::Tip => IconName::Bulb,
            Self::Important => IconName::Star,
            Self::Warning => IconName::Warning,
            Self::Caution => IconName::Error,
        }
    }

    /// The semantic color role of this callout's icon, background tint, and border.
    pub fn color(self) -> TextColor {
        match self {
            Self::Note => TextColor::Blue,
            Self::Tip => TextColor::Green,
            Self::Important => TextColor::Violet,
            Self::Warning => TextColor::Orange,
            Self::Caution => TextColor::Red,
        }
    }

    /// Localized fallback title used when the callout header omits a custom title.
    pub fn default_title(self) -> &'static str {
        match self {
            Self::Note => tr("Note"),
            Self::Tip => tr("Tip"),
            Self::Important => tr("Important"),
            Self::Warning => tr("Warning"),
            Self::Caution => tr("Caution"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_all_five_callout_headers_case_insensitively() {
        assert_eq!(
            CalloutKind::parse_header("[!note] Выноски"),
            Some((CalloutKind::Note, "Выноски"))
        );
        assert_eq!(
            CalloutKind::parse_header("[!TIP]"),
            Some((CalloutKind::Tip, ""))
        );
        assert_eq!(
            CalloutKind::parse_header("[!Important] Два решения"),
            Some((CalloutKind::Important, "Два решения"))
        );
        assert_eq!(
            CalloutKind::parse_header("[!warning] Цвет не один"),
            Some((CalloutKind::Warning, "Цвет не один"))
        );
        assert_eq!(
            CalloutKind::parse_header("[!CAUTION] Danger"),
            Some((CalloutKind::Caution, "Danger"))
        );
        // Unknown kind or text glued onto the closing bracket stays a normal quote.
        assert_eq!(CalloutKind::parse_header("[!unknown] Title"), None);
        assert_eq!(CalloutKind::parse_header("[!note]glued"), None);
        assert_eq!(CalloutKind::parse_header("Plain quote"), None);
    }
}
