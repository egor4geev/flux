use crate::membership::MembershipError::{self, InvalidAccessCode, InvalidEmail, InvalidOtp};

pub(crate) fn email(value: &str) -> Result<String, MembershipError> {
    let value = value.trim().to_lowercase();
    let (local, domain) = value.split_once('@').ok_or(InvalidEmail)?;
    if value.chars().count() > 254
        || value.chars().any(|c| c.is_whitespace() || c.is_control())
        || local.is_empty()
        || domain.contains('@')
        || !domain.contains('.')
        || domain.split('.').any(str::is_empty)
    {
        return Err(InvalidEmail);
    }
    Ok(value)
}

const MASKS: [char; 3] = ['*', '•', '…'];

/// Compare the complete hint, since a short address can be a suffix of its mask.
pub(crate) fn masked_hint(hint: &str, email: &str) -> bool {
    let hint = hint.trim();
    !hint.is_empty()
        && !hint.chars().any(|c| c.is_whitespace() || c.is_control())
        && hint.to_lowercase() != email
        && hint
            .split_once('@')
            .is_none_or(|(local, domain)| local.contains(MASKS) && !domain.contains('@'))
}

/// The hint to show while the code is on its way: the server's one if it hides the address,
/// otherwise a mask of the address the person has just entered.
pub(crate) fn shown_hint(hint: Option<String>, email: &str) -> String {
    hint.filter(|hint| {
        masked_hint(hint, email) && hint.contains(MASKS) && !hint.to_lowercase().contains(email)
    })
    .unwrap_or_else(|| mask(email))
}

fn mask(email: &str) -> String {
    let (local, domain) = email.split_once('@').unwrap_or((email, ""));
    let mut letters = local.chars();
    let first = letters.next().map(String::from).unwrap_or_default();
    // The last letter of a one- or two-letter name would show all of it.
    let last = letters.next_back().filter(|_| letters.next().is_some());
    let last = last.map(String::from).unwrap_or_default();
    format!("{first}***{last}@{domain}")
}

pub(crate) fn access_code(value: &str) -> Result<String, MembershipError> {
    let value = value.trim();
    if value.is_empty()
        || value.len() > 32
        || !value
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'-')
    {
        return Err(InvalidAccessCode);
    }
    Ok(value.to_ascii_uppercase())
}

pub(crate) fn otp(value: &str) -> Result<String, MembershipError> {
    // Pasted from an email, the code brings line breaks and no-break spaces along.
    let digits = value.replace(|c: char| c.is_whitespace() || c == '-', "");
    if digits.len() != 6 || !digits.bytes().all(|c| c.is_ascii_digit()) {
        return Err(InvalidOtp);
    }
    Ok(digits)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trims_and_normalizes_email_and_rejects_bad_addresses() {
        assert!(email("  X@Y.Z ").unwrap() == "x@y.z");
        assert!(email(&format!("{}@y.z", "x".repeat(250))).is_ok());
        assert_eq!(
            email(&format!("{}@y.z", "x".repeat(251))),
            Err(InvalidEmail)
        );
        for value in [
            "", " ", "plain", "x@y", "@y.z", "x@.z", "x@y.", "x@y..z", "x@x@y.z", "x y@y.z",
            "x\ny@y.z",
        ] {
            assert!(matches!(email(value), Err(InvalidEmail)));
        }
    }

    #[test]
    fn short_addresses_can_be_suffixes_of_their_masks() {
        assert!(masked_hint("a***a@example.invalid", "a@example.invalid"));
        assert!(!masked_hint("a@example.invalid", "a@example.invalid"));
        assert!(!masked_hint("other@example.invalid", "a@example.invalid"));
    }

    #[test]
    fn own_mask_hides_every_address() {
        for (address, expected) in [
            ("user@example.invalid", "u***r@example.invalid"),
            ("abc@example.invalid", "a***c@example.invalid"),
            ("ab@example.invalid", "a***@example.invalid"),
            ("a@example.invalid", "a***@example.invalid"),
            ("яша@example.invalid", "я***а@example.invalid"),
        ] {
            let hint = shown_hint(None, address);
            assert_eq!(hint, expected);
            assert!(masked_hint(&hint, address) && !hint.contains(address));
        }
    }

    #[test]
    fn normalizes_only_supported_code_characters() {
        for value in [
            " 01 2-345 ",
            "012345\n",
            "\r\n012345\r\n",
            "012\u{a0}345\u{a0}",
            "\u{202f}012\u{2009}345",
            "\t012\t345",
        ] {
            assert_eq!(otp(value).as_deref(), Ok("012345"), "{value:?}");
        }
        for value in ["", "12345", "1234567", "123.456", "１２３４５６"] {
            assert!(matches!(otp(value), Err(InvalidOtp)));
        }
        assert!(access_code(" a-bc1 ").unwrap() == "A-BC1");
        assert!(access_code(&"a".repeat(32)).is_ok());
        assert!(matches!(
            access_code(&"a".repeat(33)),
            Err(InvalidAccessCode)
        ));
        for value in ["", " ", "a b", "a_b", "a.b", "é"] {
            assert!(matches!(access_code(value), Err(InvalidAccessCode)));
        }
    }
}
