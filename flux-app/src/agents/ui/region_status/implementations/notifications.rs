use gpui::{Action, App};

use crate::agents as claude;
use crate::base::notification_center::NotificationGroup;
use crate::base::notifications::Notification;
use crate::base::region_guard::{self, CheckCountry, Refusal, RegionEvent};
use crate::i18n::{tr, trf};

// --- Notifications ---

/// Translates a country-guard event into the `(agent_name, notification)` pair for a window to
/// display (dismissing any prior stop notice for `agent_name`).
pub fn event_notification(event: &RegionEvent, cx: &App) -> Option<(String, Notification)> {
    match event {
        RegionEvent::Changed => None,
        RegionEvent::Blocked { agent_id, refusal } => {
            let name = crate::base::agent_registry::descriptor(agent_id.as_str(), cx)
                .map(|d| d.name)
                .unwrap_or_else(|| agent_id.as_str().to_string());
            let card = stopped(&name, refusal);
            Some((name, card))
        }
        RegionEvent::Unblocked { agent_id } => {
            let name = crate::base::agent_registry::descriptor(agent_id.as_str(), cx)
                .map(|d| d.name)
                .unwrap_or_else(|| agent_id.as_str().to_string());
            let verdict = region_guard::verdict_for(agent_id.as_str(), cx);
            let title = match verdict.location() {
                Some(location) => trf(
                    "{0} is available again · {1}",
                    &[&name, &region_guard::country_label(&location.country)],
                ),
                None => trf("{0} is available again", &[&name]),
            };
            let card = Notification::info(title)
                .group(NotificationGroup::Claude)
                .transient();
            Some((name, card))
        }
    }
}

/// Whether `card` is the notice that Flux stopped the agent named `agent_name`.
pub fn is_stop_notice_of(card: &Notification, agent_name: &str) -> bool {
    card.offers(&[CheckCountry.name()])
        && card.title.as_ref() == trf("Flux stopped {0}", &[&agent_name])
}

/// An agent became blocked and everything of it stopped: why, Check Again and the settings.
fn stopped(agent_name: &str, refusal: &Refusal) -> Notification {
    let until = match refusal.country {
        Some(_) => trf(
            "Nothing goes to {0} until the country changes.",
            &[&agent_name],
        ),
        None => trf(
            "Nothing goes to {0} until the country is known.",
            &[&agent_name],
        ),
    };
    Notification::error(trf("Flux stopped {0}", &[&agent_name]))
        .body(format!("{} {until}", refusal.reason()))
        .action(tr("Check Again"), CheckCountry)
        .action(tr("Settings…"), claude::OpenSettings)
        .group(NotificationGroup::Claude)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_block_tells_why_and_offers_a_way_out() {
        let card = stopped(
            "Claude",
            &Refusal {
                country: Some("RU".into()),
            },
        );
        assert!(card.offers(&["region::CheckCountry"]));
        assert!(card.offers(&["claude::OpenSettings"]));
    }

    #[test]
    fn only_the_same_agents_notice_goes() {
        let refusal = Refusal {
            country: Some("RU".into()),
        };
        let claude = stopped("Claude", &refusal);
        let gemini = stopped("Gemini", &refusal);
        assert!(is_stop_notice_of(&claude, "Claude"));
        assert!(!is_stop_notice_of(&gemini, "Claude"));
        assert!(is_stop_notice_of(&gemini, "Gemini"));
        // Without Check Again it is some other notification.
        let other = Notification::error("Flux stopped Claude")
            .action(tr("Settings…"), claude::OpenSettings);
        assert!(!is_stop_notice_of(&other, "Claude"));
    }
}
