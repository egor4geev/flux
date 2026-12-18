use flux_update::{Channel, CheckError, Manifest};

use crate::app::services::updates::{InstallUpdate, ShowReleaseNotes, SkipUpdate};
use crate::base::notification_center::NotificationGroup;
use crate::base::notifications::Notification;
use crate::i18n::{tr, trf};

/// The card of a new version.
pub(in crate::app::services::updates) fn available_card(manifest: &Manifest) -> Notification {
    let date = release_date(&manifest.date);
    let body = match Channel::of(&manifest.version) {
        Channel::Beta => trf("A beta of the next version · released {0}", &[&date]),
        Channel::Stable => trf("Released {0}", &[&date]),
    };
    let mut card = Notification::info(trf("Flux {0} is available", &[&manifest.version]))
        .body(body)
        .action(tr("What's New"), ShowReleaseNotes)
        .action(tr("Update and Restart"), InstallUpdate)
        .action(tr("Skip This Version"), SkipUpdate)
        .group(NotificationGroup::Updates);
    card.sticky = true;
    card
}

/// The reason of a failed check, in the interface language.
pub(in crate::app::services::updates) fn describe(error: &CheckError) -> String {
    match error {
        CheckError::Offline(_) => {
            tr("No connection to GitHub: check the network and try again").to_string()
        }
        CheckError::Server(message) => message.clone(),
        CheckError::UnsupportedFormat {
            version: Some(version),
        } => trf(
            "Flux {0} can't be installed by this version: download it from its release page",
            &[version],
        ),
        CheckError::UnsupportedFormat { version: None } => {
            tr("The new version can't be installed by this one: download it from its release page")
                .to_string()
        }
    }
}

const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

/// "2026-10-20" → "October 20, 2026" («20 октября 2026»); anything else as it is.
pub fn release_date(date: &str) -> String {
    let mut parts = date.trim().splitn(3, '-');
    let parsed = (|| {
        let year: u32 = parts.next()?.parse().ok()?;
        let month: usize = parts.next()?.parse().ok()?;
        let day: u32 = parts.next()?.parse().ok()?;
        Some((year, MONTHS.get(month.checked_sub(1)?)?, day))
    })();
    match parsed {
        Some((year, month, day)) => trf("{0} {1}, {2}", &[&month_name(month), &day, &year]),
        None => date.to_string(),
    }
}

/// The month `1..=12` as a date names it: «December» / «декабря».
pub(crate) fn month_label(month: u32) -> &'static str {
    (month as usize)
        .checked_sub(1)
        .and_then(|index| MONTHS.get(index))
        .map_or("", |name| month_name(name))
}

fn month_name(month: &str) -> &'static str {
    match month {
        "January" => tr("January"),
        "February" => tr("February"),
        "March" => tr("March"),
        "April" => tr("April"),
        "May" => tr("May"),
        "June" => tr("June"),
        "July" => tr("July"),
        "August" => tr("August"),
        "September" => tr("September"),
        "October" => tr("October"),
        "November" => tr("November"),
        _ => tr("December"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn release_dates_read_as_words() {
        assert_eq!(release_date("2026-10-20"), "October 20, 2026");
        assert_eq!(release_date("2026-1-5"), "January 5, 2026");
        assert_eq!(release_date("soon"), "soon");
        assert_eq!(release_date("2026-13-01"), "2026-13-01");
    }
}
