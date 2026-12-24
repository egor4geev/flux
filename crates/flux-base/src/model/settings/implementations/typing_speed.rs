use crate::i18n::tr;
use crate::model::settings::TypingSpeed;

impl TypingSpeed {
    /// From the slowest to the fastest.
    pub const ALL: [Self; 4] = [Self::Half, Self::Normal, Self::Faster, Self::Double];

    /// How many times faster than the normal pace.
    pub fn factor(self) -> f32 {
        match self {
            Self::Half => 0.5,
            Self::Normal => 1.,
            Self::Faster => 1.5,
            Self::Double => 2.,
        }
    }

    /// "1.5×", with the decimal mark of the interface's language.
    pub fn label(self) -> &'static str {
        match self {
            Self::Half => tr("0.5×"),
            Self::Normal => "1×",
            Self::Faster => tr("1.5×"),
            Self::Double => "2×",
        }
    }

    /// The speed a click on the current one switches to: the next faster, the slowest after the
    /// fastest.
    pub fn next(self) -> Self {
        let index = Self::ALL.iter().position(|speed| *speed == self);
        Self::ALL[index.map_or(0, |index| (index + 1) % Self::ALL.len())]
    }

    /// The speed of a number in `settings.json`; `None` for one Flux doesn't offer.
    pub(in crate::model::settings) fn from_factor(factor: f64) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|speed| (f64::from(speed.factor()) - factor).abs() < 0.001)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::settings::{parse_file, to_json};

    #[test]
    fn typing_is_on_at_the_normal_speed_by_default() {
        for text in [
            "{}",
            r#"{"agents": {}}"#,
            r#"{"agents": {"typing": "no", "typing_speed": 3}}"#,
        ] {
            let agents = parse_file(text).unwrap().agents;
            assert!(agents.typing);
            assert_eq!(agents.typing_speed, TypingSpeed::Normal);
        }
    }

    #[test]
    fn the_speed_is_kept_in_the_profile() {
        for speed in TypingSpeed::ALL {
            let mut settings = parse_file("{}").unwrap();
            settings.agents.typing = false;
            settings.agents.typing_speed = speed;
            let file = to_json(&settings);
            let written: serde_json::Value = serde_json::from_str(&file).unwrap();
            assert_eq!(written["agents"]["typing"], false);
            assert_eq!(written["agents"]["typing_speed"], f64::from(speed.factor()));
            assert_eq!(parse_file(&file).unwrap(), settings);
        }
    }

    #[test]
    fn a_click_goes_through_every_speed() {
        let mut speed = TypingSpeed::Normal;
        let seen: Vec<f32> = std::iter::repeat_with(|| {
            speed = speed.next();
            speed.factor()
        })
        .take(4)
        .collect();
        assert_eq!(seen, [1.5, 2., 0.5, 1.]);
    }
}
