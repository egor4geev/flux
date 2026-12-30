use super::super::{Certificate, Claims, input};
use crate::membership::{
    MemberRole, Membership,
    MembershipError::{self, BadAnswer, BadSignature, UnsupportedVersion},
};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use ed25519_dalek::{Signature, VerifyingKey};
use sha2::{Digest, Sha256};

// Pinned separately from the update signing key. Never take a key from the server.
pub(crate) const PUBLIC_KEY: [u8; 32] = [
    0xe3, 0xfa, 0xdb, 0x46, 0x92, 0x30, 0x01, 0x68, 0xf0, 0x15, 0x15, 0x0a, 0x6a, 0x2e, 0x5c, 0x30,
    0x6d, 0xcc, 0x74, 0xd3, 0x39, 0x0e, 0x1f, 0x64, 0x71, 0x82, 0xf2, 0x5d, 0x06, 0xe8, 0x89, 0xb5,
];

impl Certificate {
    /// Only activation knows the address. Offline reads still verify the signed digest
    /// but never need the original address or a network lookup.
    pub(crate) fn verify(
        &self,
        key: &[u8; 32],
        email: Option<&str>,
    ) -> Result<Membership, MembershipError> {
        let bytes = STANDARD
            .decode(&self.signature_b64)
            .map_err(|_| BadSignature)?;
        let signature = Signature::from_slice(&bytes).map_err(|_| BadSignature)?;
        let text = &self.payload_canonical;
        VerifyingKey::from_bytes(key)
            .and_then(|key| key.verify_strict(text.as_bytes(), &signature))
            .map_err(|_| BadSignature)?;

        let mut document: serde_json::Value = serde_json::from_str(text).map_err(|_| BadAnswer)?;
        if document["v"].as_u64().ok_or(BadAnswer)? != 2 {
            return Err(UnsupportedVersion);
        }
        // Decode the original text so duplicate fields are rejected as well.
        let claims: Claims = serde_json::from_str(text).map_err(|_| BadAnswer)?;
        let hash = &claims.email_sha256;
        if let Some(email) = email {
            if *hash != format!("{:x}", Sha256::digest(email.as_bytes())) {
                return Err(BadSignature);
            }
            // The entire signed text is persisted. Reject addresses in unexpected
            // fields too, even if they were escaped in the JSON string.
            document["email_hint"] = serde_json::Value::Null;
            if !input::masked_hint(&claims.email_hint, email) || document.to_string().contains('@')
            {
                return Err(BadAnswer);
            }
        }
        if hash.len() != 64 || !hash.bytes().all(|c| c.is_ascii_hexdigit()) {
            return Err(BadAnswer);
        }
        if !matches!(
            (claims.role, claims.member_number),
            (MemberRole::Nda, Some(0))
                | (MemberRole::Founder, Some(1..=25))
                | (MemberRole::Pioneer, Some(26..=225))
                | (
                    MemberRole::PioneerFriend | MemberRole::Resident | MemberRole::Member,
                    None
                )
        ) {
            return Err(BadAnswer);
        }
        Ok(Membership {
            role: claims.role,
            member_number: claims.member_number,
            in_status_bar: claims.status_bar_label.is_some(),
            pro_price_rub: claims.pro_price_rub,
            pro_discount_after_pct: claims.pro_discount_after_pct,
            email_hint: claims.email_hint,
            issued_at: claims.issued_at,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::membership::fixtures::{ADDRESS, HINT, claims, key, sign};
    use serde_json::json;

    #[test]
    fn production_key_matches_contract() {
        let hex: String = PUBLIC_KEY.iter().map(|b| format!("{b:02x}")).collect();
        assert!(hex == "e3fadb4692300168f015150a6a2e5c306dcc74d3390e1f647182f25d06e889b5");
    }

    #[test]
    fn valid_signature_covers_every_byte_and_uses_only_the_pinned_key() {
        let mut certificate = sign(claims());
        let member = certificate.verify(&key(), Some(ADDRESS)).unwrap();
        assert_eq!(member.role, MemberRole::Pioneer);
        assert_eq!(member.member_number, Some(26));
        assert!(member.in_status_bar);
        assert_eq!(member.pro_price_rub, Some(49));
        assert_eq!(member.pro_discount_after_pct, Some(50));
        assert!(member.email_hint == HINT);
        assert_eq!(member.issued_at, "2026-12-29T18:00:00Z");
        assert_eq!(certificate.verify(&PUBLIC_KEY, None), Err(BadSignature));
        certificate.payload_canonical.push(' ');
        assert_eq!(certificate.verify(&key(), None), Err(BadSignature));
    }

    #[test]
    fn signature_must_decode_to_exactly_64_bytes() {
        for signature in [
            "?".into(),
            STANDARD.encode([1; 63]),
            STANDARD.encode([1; 65]),
        ] {
            let mut certificate = sign(claims());
            certificate.signature_b64 = signature;
            assert_eq!(certificate.verify(&key(), None), Err(BadSignature));
        }
    }

    #[test]
    fn other_versions_are_rejected() {
        for version in [1, 3] {
            let payload = json!({"v":version});
            assert_eq!(sign(payload).verify(&key(), None), Err(UnsupportedVersion));
        }
    }

    #[test]
    fn every_role_has_its_own_number_range() {
        for (role, valid) in [
            ("nda", vec![Some(0)]),
            ("founder", vec![Some(1), Some(25)]),
            ("pioneer", vec![Some(26), Some(225)]),
            ("pioneer_friend", vec![None]),
            ("resident", vec![None]),
            ("member", vec![None]),
            ("unrecognized", vec![]),
        ] {
            for number in [
                None,
                Some(0),
                Some(1),
                Some(25),
                Some(26),
                Some(225),
                Some(226),
            ] {
                let mut payload = claims();
                payload["role"] = role.into();
                payload["member_number"] = json!(number);
                payload["status_bar_label"] = json!(null);
                let result = sign(payload).verify(&key(), None);
                if valid.contains(&number) {
                    assert!(!result.unwrap().in_status_bar);
                } else {
                    assert_eq!(result, Err(BadAnswer));
                }
            }
        }
    }

    #[test]
    fn a_valid_signature_does_not_authorize_another_email_or_an_unmasked_address() {
        let mut payload = claims();
        assert_eq!(
            sign(payload.clone()).verify(&key(), Some("other@example.invalid")),
            Err(BadSignature)
        );
        let mut extra = payload.clone();
        extra["email"] = ADDRESS.into();
        assert_eq!(sign(extra).verify(&key(), Some(ADDRESS)), Err(BadAnswer));
        payload["email_hint"] = ADDRESS.to_uppercase().into();
        assert_eq!(sign(payload).verify(&key(), Some(ADDRESS)), Err(BadAnswer));
    }
}
