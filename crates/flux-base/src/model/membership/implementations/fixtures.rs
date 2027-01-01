use super::super::Certificate;
use base64::{Engine as _, engine::general_purpose::STANDARD};
use ed25519_dalek::{Signer, SigningKey};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

pub(crate) const ADDRESS: &str = "sample@example.invalid";
pub(crate) const HINT: &str = "s***e@example.invalid";

fn signer() -> SigningKey {
    SigningKey::from_bytes(&[17; 32])
}

pub(crate) fn key() -> [u8; 32] {
    signer().verifying_key().to_bytes()
}

pub(crate) fn claims() -> Value {
    json!({
        "v": 2, "role": "pioneer", "member_number": 26,
        "label": "Pioneer #26", "status_bar_label": "Pioneer #26",
        "pro_price_rub": 49, "pro_discount_after_pct": 50,
        "email_hint": HINT,
        "email_sha256": format!("{:x}", Sha256::digest(ADDRESS.as_bytes())),
        "issued_at": "2026-12-29T18:00:00Z"
    })
}

pub(crate) fn sign(value: Value) -> Certificate {
    let payload_canonical = value.to_string();
    let signature = signer().sign(payload_canonical.as_bytes());
    Certificate {
        payload_canonical,
        signature_b64: STANDARD.encode(signature.to_bytes()),
    }
}
