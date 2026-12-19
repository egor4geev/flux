use flux_plugin::api::ui::ReplyKeyboard;

/// A button's height, and the gap between buttons and rows.
pub(in crate::plugins::ui::conversation::keyboard) const BUTTON_HEIGHT: f32 = 30.;

pub(in crate::plugins::ui::conversation::keyboard) const GAP: f32 = 4.;

/// Room on either side of a button's text (its mark sits in the right one).
pub(in crate::plugins::ui::conversation::keyboard) const BUTTON_PADDING_X: f32 = 14.;

/// The widths of a row of `count` buttons across `width`: even shares, [`GAP`] between them.
pub(in crate::plugins::ui::conversation) fn row_widths(count: usize, width: f32) -> Vec<f32> {
    if count == 0 {
        return Vec::new();
    }
    let share = ((width - GAP * (count - 1) as f32) / count as f32).max(0.);
    vec![share; count]
}

/// The width a keyboard asks of its bubble, its buttons' texts measured (`texts`, by rows): the
/// widest row with each of its buttons as wide as the row's widest text needs.
pub(in crate::plugins::ui::conversation) fn needed_width(texts: &[Vec<f32>]) -> f32 {
    texts
        .iter()
        .filter(|row| !row.is_empty())
        .map(|row| {
            let widest = row.iter().copied().fold(0., f32::max) + 2. * BUTTON_PADDING_X;
            widest * row.len() as f32 + GAP * (row.len() - 1) as f32
        })
        .fold(0., f32::max)
}

/// The height the buttons take under a bubble, the gap over them included: the avatar beside
/// the message stands this much higher, by the bubble's foot.
pub(in crate::plugins::ui::conversation) fn height(rows: usize) -> f32 {
    rows as f32 * (BUTTON_HEIGHT + GAP)
}

/// What the field shows of the bot's keyboard (`open`: the user's ⌨): (its rows over the field,
/// the ⌨ button in the field). A keyboard without rows is only a placeholder.
pub(in crate::plugins::ui::conversation) fn reply_keyboard_shows(
    keyboard: Option<&ReplyKeyboard>,
    open: bool,
) -> (bool, bool) {
    let rows = keyboard.is_some_and(|keyboard| keyboard.rows.iter().any(|row| !row.is_empty()));
    (rows && open, rows)
}

/// The field's placeholder: the bot's keyboard's while it is there, else the composer's.
pub(in crate::plugins::ui::conversation) fn field_placeholder(
    composer: Option<&str>,
    keyboard: Option<&ReplyKeyboard>,
) -> String {
    keyboard
        .and_then(|keyboard| keyboard.placeholder.clone())
        .filter(|placeholder| !placeholder.is_empty())
        .or_else(|| composer.map(str::to_string))
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use flux_plugin::api::ui::{KeyboardButton, KeyboardKind};

    #[test]
    fn a_rows_buttons_share_its_width_evenly() {
        assert!(row_widths(0, 300.).is_empty());
        assert_eq!(row_widths(1, 300.), vec![300.]);
        // Two buttons: one gap between them.
        assert_eq!(row_widths(2, 300.), vec![148., 148.]);
        let three = row_widths(3, 300.);
        assert_eq!(three.len(), 3);
        assert!((three.iter().sum::<f32>() + 2. * GAP - 300.).abs() < 0.01);
        // Never below nothing, however narrow.
        assert_eq!(row_widths(4, 4.), vec![0.; 4]);
    }

    #[test]
    fn a_keyboard_asks_for_its_widest_row() {
        assert_eq!(needed_width(&[]), 0.);
        assert_eq!(needed_width(&[Vec::new()]), 0.);
        // One button: its text and the padding.
        assert_eq!(needed_width(&[vec![60.]]), 60. + 2. * BUTTON_PADDING_X);
        // A row of two takes twice its widest button and a gap; the widest row wins.
        let two = 2. * (80. + 2. * BUTTON_PADDING_X) + GAP;
        assert_eq!(needed_width(&[vec![60.], vec![30., 80.]]), two);
        assert_eq!(height(0), 0.);
        assert_eq!(height(2), 2. * (BUTTON_HEIGHT + GAP));
    }

    fn keyboard(rows: Vec<Vec<&str>>, placeholder: Option<&str>) -> ReplyKeyboard {
        ReplyKeyboard {
            rows: rows
                .into_iter()
                .map(|row| {
                    row.into_iter()
                        .map(|text| KeyboardButton {
                            id: text.to_string(),
                            text: text.to_string(),
                            kind: KeyboardKind::Action,
                        })
                        .collect()
                })
                .collect(),
            placeholder: placeholder.map(str::to_string),
            open: true,
        }
    }

    #[test]
    fn a_bots_keyboard_shows_over_the_field_behind_its_button() {
        // None: no rows, no ⌨.
        assert_eq!(reply_keyboard_shows(None, true), (false, false));
        let two = keyboard(vec![vec!["Moscow", "Paris"], vec!["Cancel"]], None);
        assert_eq!(reply_keyboard_shows(Some(&two), true), (true, true));
        // Hidden behind ⌨: the button stays.
        assert_eq!(reply_keyboard_shows(Some(&two), false), (false, true));
        // A forced reply: no rows (or empty ones) — only the placeholder.
        let reply = keyboard(vec![Vec::new()], Some("Your city"));
        assert_eq!(reply_keyboard_shows(Some(&reply), true), (false, false));
    }

    #[test]
    fn the_bots_placeholder_takes_the_fields_place() {
        let reply = keyboard(Vec::new(), Some("Your city"));
        assert_eq!(
            field_placeholder(Some("Message…"), Some(&reply)),
            "Your city"
        );
        let plain = keyboard(vec![vec!["Yes"]], Some(""));
        assert_eq!(
            field_placeholder(Some("Message…"), Some(&plain)),
            "Message…"
        );
        assert_eq!(field_placeholder(Some("Message…"), None), "Message…");
        assert_eq!(field_placeholder(None, None), "");
    }
}
