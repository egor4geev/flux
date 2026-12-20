use crate::i18n::{tr, trf};
use flux_update::install::CannotInstall;
use flux_update::{CheckError, Manifest};

/// The page of a release: its notes, its downloads.
pub fn release_page(manifest: &Manifest) -> String {
    manifest
        .notes_url
        .clone()
        .filter(|url| !url.is_empty())
        .unwrap_or_else(|| flux_update::release_page(&manifest.version))
}

/// The explanation and download link for a manual installation, before opening the dialog.
pub(in crate::app) fn install_message(
    reason: CannotInstall,
    manifest: &Manifest,
) -> (String, String) {
    let message = match &reason {
        // Windows: Flux is a folder with Flux.exe, the installer's or an unpacked zip's.
        CannotInstall::NotBundled if cfg!(windows) => tr(
            "This Flux isn't a released Flux.exe (a build from the sources). Download the new version from its release page.",
        )
        .to_string(),
        CannotInstall::NotBundled => tr(
            "This Flux doesn't run from an app bundle (a build from the sources). Download the new version from its release page.",
        )
        .to_string(),
        CannotInstall::ReadOnly(folder) if cfg!(windows) => trf(
            "Flux can't write to {0}. Download the installer of the new version and run it: it installs Flux in your own folder.",
            &[&flux_platform::paths::tilde(folder)],
        ),
        CannotInstall::ReadOnly(folder) => trf(
            "Flux can't write to {0}. Download the new version and replace Flux yourself, or move Flux to a folder you can change, such as Applications.",
            &[&flux_platform::paths::tilde(folder)],
        ),
        CannotInstall::Translocated => tr(
            "Flux runs from the disk image or another read-only place. Move Flux to the Applications folder, open it from there and update again.",
        )
        .to_string(),
    };
    let download = manifest
        .platform()
        .and_then(|platform| platform.installer.clone())
        .unwrap_or_else(|| release_page(manifest));
    (message, download)
}

/// The reason of a failed check, in the interface language.
pub(in crate::app) fn describe(error: &CheckError) -> String {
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

    #[test]
    fn manual_installation_falls_back_to_the_release_page() {
        let mut manifest = Manifest {
            format: 1,
            version: flux_update::Version::new(0, 2, 0),
            channel: flux_update::Channel::Stable,
            date: String::new(),
            notes: String::new(),
            notes_url: Some("https://example.com/release".into()),
            platforms: Default::default(),
        };
        let (message, link) = install_message(CannotInstall::NotBundled, &manifest);
        assert!(!message.is_empty());
        assert_eq!(link, "https://example.com/release");
        manifest.notes_url = Some(String::new());
        assert_eq!(
            release_page(&manifest),
            flux_update::release_page(&manifest.version)
        );
    }
}
