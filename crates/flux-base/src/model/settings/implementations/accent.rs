use crate::model::settings::Accent;

impl Accent {
    /// As it is written in `settings.json`: "theme", "system" or "#387bd5".
    pub fn key(self) -> String {
        match self {
            Accent::Theme => "theme".to_string(),
            Accent::System => "system".to_string(),
            Accent::Color(color) => format!("#{:06x}", color & 0xff_ff_ff),
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        match key.trim() {
            "theme" => Some(Accent::Theme),
            "system" => Some(Accent::System),
            color => {
                let digits = color.strip_prefix('#')?;
                let whole =
                    digits.len() == 6 && digits.bytes().all(|digit| digit.is_ascii_hexdigit());
                let color = whole.then(|| u32::from_str_radix(digits, 16).ok())??;
                Some(Accent::Color(color))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_accent_reads_back_as_written_and_drops_what_is_no_color() {
        for accent in [Accent::Theme, Accent::System, Accent::Color(0x00_0a_ff)] {
            assert_eq!(Accent::from_key(&accent.key()), Some(accent));
        }
        assert_eq!(Accent::Color(0x38_7b_d5).key(), "#387bd5");
        assert_eq!(Accent::from_key("#387BD5"), Some(Accent::Color(0x38_7b_d5)));
        for broken in ["", "#", "#fff", "#+12345", "387bd5", "#12345я", "blue"] {
            assert_eq!(Accent::from_key(broken), None, "{broken}");
        }
    }
}
