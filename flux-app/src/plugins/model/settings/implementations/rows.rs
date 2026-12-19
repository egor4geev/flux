use flux_plugin::manifest::SettingKind;

use crate::plugins::model::settings::SettingRow;

/// Groups manifest fields into rows on the UI thread before rendering the page.
pub(in crate::plugins) fn setting_rows(kinds: &[&SettingKind]) -> Vec<SettingRow> {
    // Buttons that follow one another share a line; next to a status line (just before or
    // just after it) they join its card.
    let is_button =
        |kinds: &[&SettingKind], index: usize| matches!(kinds[index], SettingKind::Button { .. });
    let is_status = |kinds: &[&SettingKind], index: usize| {
        kinds
            .get(index)
            .is_some_and(|kind| matches!(kind, SettingKind::Status))
    };
    let mut fields: Vec<SettingRow> = Vec::new();
    let mut index = 0;
    while index < kinds.len() {
        if is_button(kinds, index) {
            let start = index;
            while index < kinds.len() && is_button(kinds, index) {
                index += 1;
            }
            let buttons: Vec<usize> = (start..index).collect();
            if is_status(kinds, index) {
                fields.push(SettingRow::Status(index, buttons));
                index += 1;
            } else {
                fields.push(SettingRow::Buttons(buttons));
            }
        } else if is_status(kinds, index) {
            let status = index;
            index += 1;
            let start = index;
            while index < kinds.len() && is_button(kinds, index) {
                index += 1;
            }
            let buttons: Vec<usize> = (start..index).collect();
            fields.push(SettingRow::Status(status, buttons));
        } else {
            fields.push(SettingRow::Field(index));
            index += 1;
        }
    }
    fields
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adjacent_buttons_join_one_status_in_manifest_order() {
        let button = SettingKind::Button {
            command: "run".into(),
            argument: None,
        };
        let status = SettingKind::Status;
        let field = SettingKind::String;
        assert_eq!(
            setting_rows(&[
                &button, &button, &status, &field, &status, &button, &status, &field, &button
            ]),
            vec![
                SettingRow::Status(2, vec![0, 1]),
                SettingRow::Field(3),
                SettingRow::Status(4, vec![5]),
                SettingRow::Status(6, vec![]),
                SettingRow::Field(7),
                SettingRow::Buttons(vec![8]),
            ]
        );
    }
}
