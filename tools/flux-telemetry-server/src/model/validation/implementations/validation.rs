use chrono::{DateTime, Utc};
use uuid::{Uuid, Version};

use crate::api::EventBatch;

use super::super::enums::validation_error::ValidationError;
use super::super::structs::validated_batch::ValidatedBatch;
use super::super::structs::validated_event::ValidatedEvent;

/// Maximum number of events accepted in a single telemetry batch.
pub const MAX_EVENTS_PER_BATCH: usize = 128;

/// Earliest accepted Unix timestamp (2020-01-01T00:00:00Z).
const MIN_EVENT_TIMESTAMP: i64 = 1_577_836_800;

/// Maximum allowed client clock skew ahead of server UTC time (24 hours).
const MAX_FUTURE_SKEW_SECS: i64 = 86_400;

const MAX_VERSION_LEN: usize = 32;

/// Validates an incoming `EventBatch` against the v1/v2 contract.
pub fn validate_batch(
    batch: EventBatch,
    now_unix_secs: i64,
) -> Result<ValidatedBatch, ValidationError> {
    if !super::metadata::valid(&batch) {
        return Err(ValidationError::InvalidMetadata);
    }
    let batch_id = parse_uuid_v4(&batch.batch_id).ok_or(ValidationError::InvalidBatchId)?;
    let install_id = parse_uuid_v4(&batch.install_id).ok_or(ValidationError::InvalidInstallId)?;

    if !is_valid_app_version(&batch.app_version) {
        return Err(ValidationError::InvalidAppVersion);
    }

    if batch.events.is_empty() {
        return Err(ValidationError::EmptyEvents);
    }
    if batch.events.len() > MAX_EVENTS_PER_BATCH {
        return Err(ValidationError::TooManyEvents {
            max: MAX_EVENTS_PER_BATCH,
            actual: batch.events.len(),
        });
    }

    let max_ts = now_unix_secs.saturating_add(MAX_FUTURE_SKEW_SECS);
    let mut validated_events = Vec::with_capacity(batch.events.len());
    for (index, item) in batch.events.into_iter().enumerate() {
        if item.at < MIN_EVENT_TIMESTAMP || item.at > max_ts {
            return Err(ValidationError::InvalidEventTimestamp { index });
        }
        let dt = DateTime::<Utc>::from_timestamp(item.at, 0)
            .ok_or(ValidationError::InvalidEventTimestamp { index })?;
        validated_events.push(ValidatedEvent {
            item,
            day: dt.format("%Y-%m-%d").to_string(),
        });
    }

    Ok(ValidatedBatch {
        channel: batch.channel.unwrap_or(crate::api::Channel::Stable),
        system_profile: batch.system_profile,
        environment: batch.environment,
        batch_id,
        install_id,
        app_version: batch.app_version,
        os: batch.os,
        arch: batch.arch,
        events: validated_events,
    })
}

/// Validates that `version` is strictly `MAJOR.MINOR.PATCH` or `MAJOR.MINOR.PATCH-beta.N[.N]`.
pub fn is_valid_app_version(version: &str) -> bool {
    if version.is_empty() || version.len() > MAX_VERSION_LEN || !version.is_ascii() {
        return false;
    }

    let (core, beta_opt) = match version.split_once('-') {
        Some((core, rest)) => (core, Some(rest)),
        None => (version, None),
    };

    if !is_valid_semver_core(core) {
        return false;
    }

    match beta_opt {
        None => true,
        Some(rest) => is_valid_beta_suffix(rest),
    }
}

pub fn parse_uuid_v4(raw: &str) -> Option<String> {
    if raw.len() != 36 {
        return None;
    }
    let parsed = Uuid::try_parse(raw).ok()?;
    if parsed.get_variant() != uuid::Variant::RFC4122
        || parsed.get_version() != Some(Version::Random)
    {
        return None;
    }
    Some(parsed.hyphenated().to_string())
}

fn is_valid_semver_core(core: &str) -> bool {
    let mut parts = core.split('.');
    let Some(major) = parts.next() else {
        return false;
    };
    let Some(minor) = parts.next() else {
        return false;
    };
    let Some(patch) = parts.next() else {
        return false;
    };
    if parts.next().is_some() {
        return false;
    }
    is_semver_uint(major) && is_semver_uint(minor) && is_semver_uint(patch)
}

fn is_valid_beta_suffix(suffix: &str) -> bool {
    let Some(numbers) = suffix.strip_prefix("beta.") else {
        return false;
    };
    let mut parts = numbers.split('.');
    let Some(first) = parts.next() else {
        return false;
    };
    if !is_semver_uint(first) {
        return false;
    }
    match parts.next() {
        None => true,
        Some(second) => is_semver_uint(second) && parts.next().is_none(),
    }
}

fn is_semver_uint(part: &str) -> bool {
    if part.is_empty() || !part.bytes().all(|b| b.is_ascii_digit()) {
        return false;
    }
    if part.len() > 1 && part.starts_with('0') {
        return false;
    }
    part.parse::<u32>().is_ok()
}

#[cfg(test)]
mod tests {
    use uuid::Uuid;

    use crate::api::{Arch, EventBatch, EventItem, EventKind, OperatingSystem};

    use super::{is_valid_app_version, validate_batch, ValidationError};

    fn sample_batch(events: Vec<EventItem>) -> EventBatch {
        EventBatch {
            channel: None,
            schema_version: None,
            system_profile: None,
            environment: None,
            batch_id: Uuid::new_v4().to_string(),
            install_id: Uuid::new_v4().to_string(),
            app_version: "0.11.0-beta.4".to_string(),
            os: OperatingSystem::Macos,
            arch: Arch::Aarch64,
            events,
        }
    }

    #[test]
    fn accepts_valid_semver_and_beta_versions() {
        for valid in [
            "0.11.0",
            "1.0.0",
            "12.34.56",
            "0.11.0-beta.1",
            "0.11.0-beta.4",
            "0.11.0-beta.2.1",
            "0.11.0-beta.0",
        ] {
            assert!(is_valid_app_version(valid), "expected valid: {valid}");
        }
    }

    #[test]
    fn rejects_invalid_versions() {
        for invalid in [
            "",
            "v0.11.0",
            "0.11",
            "0.11.0.1",
            "01.11.0",
            "0.11.0-alpha.1",
            "0.11.0-rc.1",
            "0.11.0-beta",
            "0.11.0-beta.",
            "0.11.0-beta.01",
            "0.11.0-beta.1.2.3",
            "0.11.0+build.1",
            "0.11.0-beta.4+dirty",
        ] {
            assert!(
                !is_valid_app_version(invalid),
                "expected invalid: {invalid}"
            );
        }
    }

    #[test]
    fn validates_canonical_uuid_v4_only() {
        let now = 1_798_400_500;
        let mut batch = sample_batch(vec![EventItem {
            value: None,
            reason: None,
            provider: None,
            adapter: None,
            at: 1_798_400_000,
            kind: EventKind::BoardShow,
        }]);
        // UUID v1 (not v4)
        batch.batch_id = "6ba7b810-9dad-11d1-80b4-00c04fd430c8".to_string();
        assert_eq!(
            validate_batch(batch.clone(), now),
            Err(ValidationError::InvalidBatchId)
        );

        batch.batch_id = Uuid::new_v4().to_string();
        batch.install_id = "not-a-uuid".to_string();
        assert_eq!(
            validate_batch(batch, now),
            Err(ValidationError::InvalidInstallId)
        );
    }

    #[test]
    fn rejects_empty_and_oversized_batches() {
        let now = 1_798_400_500;
        assert_eq!(
            validate_batch(sample_batch(vec![]), now),
            Err(ValidationError::EmptyEvents)
        );

        let too_many = (0..129)
            .map(|i| EventItem {
                value: None,
                reason: None,
                provider: None,
                adapter: None,
                at: 1_798_400_000 + i,
                kind: EventKind::TimeEditor,
            })
            .collect();
        assert_eq!(
            validate_batch(sample_batch(too_many), now),
            Err(ValidationError::TooManyEvents {
                max: 128,
                actual: 129
            })
        );
    }

    #[test]
    fn rejects_timestamps_too_old_or_too_far_in_future() {
        let now = 1_798_400_500;
        assert_eq!(
            validate_batch(
                sample_batch(vec![EventItem {
                    value: None,
                    reason: None,
                    provider: None,
                    adapter: None,
                    at: 1_000_000,
                    kind: EventKind::Crash,
                }]),
                now
            ),
            Err(ValidationError::InvalidEventTimestamp { index: 0 })
        );

        assert_eq!(
            validate_batch(
                sample_batch(vec![EventItem {
                    value: None,
                    reason: None,
                    provider: None,
                    adapter: None,
                    at: now + 90_000,
                    kind: EventKind::Crash,
                }]),
                now
            ),
            Err(ValidationError::InvalidEventTimestamp { index: 0 })
        );
    }
}
