use crate::model::i18n::tr;

/// The month `1..=12` as a date names it: "December" / "декабря".
pub fn month_label(month: u32) -> &'static str {
    match month {
        1 => tr("January"),
        2 => tr("February"),
        3 => tr("March"),
        4 => tr("April"),
        5 => tr("May"),
        6 => tr("June"),
        7 => tr("July"),
        8 => tr("August"),
        9 => tr("September"),
        10 => tr("October"),
        11 => tr("November"),
        12 => tr("December"),
        _ => "",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn month_label_maps_valid_and_out_of_range_months() {
        assert_eq!(month_label(1), tr("January"));
        assert_eq!(month_label(12), tr("December"));
        assert_eq!(month_label(0), "");
        assert_eq!(month_label(13), "");
    }
}
