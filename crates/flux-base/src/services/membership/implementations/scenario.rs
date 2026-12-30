use crate::membership::{
    CodeSent, MemberRole, Membership,
    MembershipError::{self, Offline, TooManyRequests, UnknownAddress, WrongCode},
};
use std::{env, path::PathBuf, time::Duration};

pub(super) fn configure(
    path: Option<PathBuf>,
) -> (Option<PathBuf>, Option<MemberRole>, Option<String>) {
    configuration(
        path,
        env::var_os("FLUX_SETTINGS_FILE").is_some_and(|s| !s.is_empty()),
        env::var("FLUX_SCENARIO_MEMBERSHIP").ok(),
        env::var("FLUX_SCENARIO_MEMBERSHIP_API").ok(),
    )
}

fn configuration(
    path: Option<PathBuf>,
    has_settings: bool,
    role_name: Option<String>,
    api: Option<String>,
) -> (Option<PathBuf>, Option<MemberRole>, Option<String>) {
    let isolated = !has_settings || role_name.is_some() || api.is_some();
    let role = role_name.and_then(|name| serde_json::from_value(name.into()).ok());
    if isolated {
        (None, role, Some(api.unwrap_or_else(|| "offline".into())))
    } else {
        (path, None, None)
    }
}

pub(super) fn membership(role: MemberRole) -> Membership {
    use MemberRole::*;
    let (member_number, pro_price_rub, pro_discount_after_pct) = match role {
        Nda => (Some(0), Some(0), None),
        Founder => (Some(1), Some(0), None),
        Pioneer => (Some(26), Some(49), Some(50)),
        PioneerFriend | Resident | Member => (None, None, None),
    };
    Membership {
        role,
        member_number,
        in_status_bar: role != Member,
        pro_price_rub,
        pro_discount_after_pct,
        email_hint: "d***o@example.invalid".into(),
        issued_at: "2026-12-29T18:00:00Z".into(),
    }
}

pub(super) fn request(api: &str) -> Result<CodeSent, MembershipError> {
    match api {
        "ok" | "wrong" => Ok(CodeSent {
            email_hint: membership(MemberRole::Member).email_hint,
            expires_in: Duration::from_secs(900),
        }),
        "unknown" => Err(UnknownAddress),
        "busy" => Err(TooManyRequests),
        _ => Err(Offline),
    }
}

pub(super) fn confirm(api: &str, role: Option<MemberRole>) -> Result<Membership, MembershipError> {
    request(api)?;
    if api == "wrong" {
        return Err(WrongCode);
    }
    Ok(membership(role.unwrap_or(MemberRole::Pioneer)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use MemberRole::*;

    #[test]
    fn scenarios_without_an_explicit_profile_cannot_use_disk_or_network() {
        let path = Some(PathBuf::from("beta-badge.json"));
        let (file, role, api) = configuration(path.clone(), false, None, None);
        assert!(file.is_none() && role.is_none());
        assert_eq!(api.as_deref(), Some("offline"));
        assert_eq!(configuration(path.clone(), true, None, None).0, path);
        assert!(
            configuration(path, true, None, Some("ok".into()))
                .0
                .is_none()
        );
    }

    #[test]
    fn every_screen_fixture_is_isolated_and_follows_the_contract() {
        for (name, role, number) in [
            ("nda", Nda, Some(0)),
            ("founder", Founder, Some(1)),
            ("pioneer", Pioneer, Some(26)),
            ("pioneer_friend", PioneerFriend, None),
            ("resident", Resident, None),
            ("member", Member, None),
        ] {
            let (path, selected, _) =
                configuration(Some("unused".into()), true, Some(name.into()), None);
            assert!(path.is_none());
            let member = membership(selected.unwrap());
            assert_eq!(member.role, role);
            assert_eq!(member.member_number, number);
            assert_eq!(member.in_status_bar, role != Member);
        }
    }

    #[test]
    fn simulated_errors_match_the_activation_step() {
        for (api, error) in [
            ("unknown", UnknownAddress),
            ("busy", TooManyRequests),
            ("offline", Offline),
        ] {
            assert_eq!(request(api), Err(error));
            assert_eq!(confirm(api, None), Err(error));
        }
        assert!(request("wrong").is_ok());
        assert_eq!(confirm("wrong", None), Err(WrongCode));
    }
}
