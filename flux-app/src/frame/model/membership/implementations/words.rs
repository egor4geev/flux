//! What the interface says of a status and of what went wrong on the way to it.

use std::time::Duration;

use flux_base::membership::{MemberRole, Membership, MembershipError};

use crate::app::updates;
use crate::frame::model::membership::Operation;
use crate::i18n::{tr, trf};

/// The status in words: the role, and the number of those who have one. In the language of the
/// interface, not in the server's.
pub(crate) fn role_name(membership: &Membership) -> String {
    let (numbered, plain) = match membership.role {
        MemberRole::Nda => ("NDA #{0}", "NDA"),
        MemberRole::Founder => (tr("Founder #{0}"), tr("Founder")),
        MemberRole::Pioneer => (tr("Pioneer #{0}"), tr("Pioneer")),
        MemberRole::PioneerFriend => return tr("Pioneer").into(),
        MemberRole::Resident => return tr("Resident").into(),
        MemberRole::Member => return tr("Member").into(),
    };
    match membership.member_number {
        Some(number) => numbered.replace("{0}", &number.to_string()),
        None => plain.into(),
    }
}

/// The hidden letters as dots.
pub(in crate::frame) fn masked(hint: &str) -> String {
    hint.replace('*', "•")
}

/// «Confirmed December 29, 2026», from the time the certificate was signed at.
pub(in crate::frame) fn confirmed_on(membership: &Membership) -> String {
    let issued = membership.issued_at.as_str();
    let date = issued.split_once('T').map_or(issued, |(date, _)| date);
    trf("Confirmed {0}", &[&updates::release_date(date)])
}

/// What Pro costs with this status, when there is a price of its own.
pub(in crate::frame) fn price_line(membership: &Membership) -> Option<String> {
    let price = membership.pro_price_rub.filter(|price| *price > 0)?;
    Some(match membership.pro_discount_after_pct {
        Some(discount) => trf(
            "The first year of Pro is {0} ₽ a month, then {1}% off for good",
            &[&price, &discount],
        ),
        None => trf("The first year of Pro is {0} ₽ a month", &[&price]),
    })
}

/// «1:05».
pub(in crate::frame) fn countdown(left: Duration) -> String {
    // The last second is still a second.
    let seconds = left.as_millis().div_ceil(1000);
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

/// What went wrong and what to do, without the server's codes.
pub(in crate::frame) fn explain(operation: Operation, error: MembershipError) -> &'static str {
    use MembershipError::*;
    match (operation, error) {
        (Operation::Unlink, _) => tr("Couldn’t remove the status file. Try again."),
        (_, InvalidEmail) => {
            tr("This doesn’t look like an email. Check it, for example name@example.com.")
        }
        (_, InvalidAccessCode) => {
            tr("An access code has only Latin letters, digits and hyphens. Check it.")
        }
        (_, InvalidOtp) => tr("The code is the six digits from the email."),
        (_, UnknownAddress) => tr(
            "This email isn’t on the beta list. Sign up on the site, or enter an access code from a friend.",
        ),
        (_, WrongCode) => {
            tr("The code is wrong or out of date. Check the digits or get a new one.")
        }
        (Operation::Confirm, TooManyRequests) => {
            tr("Too many tries. Get a new code in a couple of minutes.")
        }
        (_, TooManyRequests) => tr(
            "Too many emails. A new one can be sent once in two minutes, three times a day at most.",
        ),
        (_, Offline) => tr("No connection to fluxeditor.tech. Check the network and try again."),
        (_, Timeout) => tr("The server is taking too long to answer. Try again in a minute."),
        // The server refused what was typed, it isn't broken.
        (Operation::Confirm, Server(400..=499)) => {
            tr("The server didn’t accept the code. Check the digits or get a new one.")
        }
        (_, Server(400..=499)) => {
            tr("The server didn’t accept the email or the access code. Check them.")
        }
        (_, Server(_)) => tr("The server isn’t working right now. Try again later."),
        (_, BadAnswer | BadSignature) => {
            tr("The server’s answer couldn’t be verified, so nothing has changed. Try again later.")
        }
        (_, UnsupportedVersion) => tr("This status needs a newer Flux. Update it and try again."),
        (_, Storage) => tr("Couldn’t save the status on this computer. Check the free space."),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    fn member(role: MemberRole, member_number: Option<u32>) -> Membership {
        Membership {
            role,
            member_number,
            in_status_bar: role != MemberRole::Member,
            pro_price_rub: None,
            pro_discount_after_pct: None,
            email_hint: "r***r@example.com".into(),
            issued_at: "2026-12-29T18:00:00Z".into(),
        }
    }

    #[test]
    fn every_role_has_its_name_and_number() {
        use MemberRole::*;
        let names = [
            (Nda, Some(0), "NDA #0"),
            (Founder, Some(7), "Founder #7"),
            (Pioneer, Some(26), "Pioneer #26"),
            (Pioneer, None, "Pioneer"),
            (PioneerFriend, None, "Pioneer"),
            (Resident, None, "Resident"),
            (Member, None, "Member"),
        ];
        for (role, number, name) in names {
            assert_eq!(role_name(&member(role, number)), name);
        }
    }

    #[test]
    fn the_status_tells_the_address_the_date_and_the_price() {
        let mut pioneer = member(MemberRole::Pioneer, Some(26));
        assert_eq!(masked(&pioneer.email_hint), "r•••r@example.com");
        assert_eq!(confirmed_on(&pioneer), "Confirmed December 29, 2026");
        assert_eq!(price_line(&pioneer), None);
        pioneer.pro_price_rub = Some(0);
        assert_eq!(price_line(&pioneer), None);
        (pioneer.pro_price_rub, pioneer.pro_discount_after_pct) = (Some(49), Some(50));
        assert_eq!(
            price_line(&pioneer).as_deref(),
            Some("The first year of Pro is 49 ₽ a month, then 50% off for good")
        );
    }

    #[test]
    fn a_countdown_reads_as_a_clock() {
        assert_eq!(countdown(Duration::from_millis(119_400)), "2:00");
        assert_eq!(countdown(Duration::from_secs(65)), "1:05");
        assert_eq!(countdown(Duration::from_millis(300)), "0:01");
    }

    #[test]
    fn every_failure_is_said_in_words() {
        use MembershipError::*;
        let failures = [
            InvalidEmail,
            InvalidAccessCode,
            InvalidOtp,
            UnknownAddress,
            WrongCode,
            TooManyRequests,
            Offline,
            Timeout,
            Server(400),
            Server(503),
            BadAnswer,
            UnsupportedVersion,
            Storage,
        ];
        for operation in [Operation::Request, Operation::Confirm] {
            let said: HashSet<&str> = failures.map(|it| explain(operation, it)).into();
            assert_eq!(said.len(), failures.len(), "each has words of its own");
            for text in said {
                assert!(!text.contains("400") && !text.contains("503"), "{text}");
            }
            // A refusal is about what was typed, not about the server.
            let refused = explain(operation, Server(400));
            assert!(refused.contains("Check"), "{refused}");
            assert_ne!(refused, explain(operation, Server(500)));
            assert_eq!(
                explain(operation, BadAnswer),
                explain(operation, BadSignature)
            );
        }
        assert_ne!(
            explain(Operation::Unlink, Storage),
            explain(Operation::Confirm, Storage)
        );
    }
}
