//! Versions compared as semver, and the updates of installed plugins.

use std::cmp::Ordering as Order;

use crate::services::catalog::{Index, IndexEntry};

/// Whether version `candidate` is newer than `current` (`1.10.0` > `1.9.2`; a pre-release is older
/// than its release: `1.0.0-beta.2` < `1.0.0`; build metadata after `+` doesn't count).
pub fn is_newer(candidate: &str, current: &str) -> bool {
    compare_versions(candidate, current) == Order::Greater
}

/// Versions compared as SemVer: the numbers, then the pre-release (none is newest).
pub fn compare_versions(a: &str, b: &str) -> Order {
    let (core_a, pre_a) = split_version(a);
    let (core_b, pre_b) = split_version(b);
    let parts_a: Vec<&str> = core_a.split('.').collect();
    let parts_b: Vec<&str> = core_b.split('.').collect();
    for i in 0..parts_a.len().max(parts_b.len()) {
        let x = parts_a.get(i).copied().unwrap_or("0");
        let y = parts_b.get(i).copied().unwrap_or("0");
        let order = compare_identifiers(x, y);
        if order != Order::Equal {
            return order;
        }
    }
    match (pre_a, pre_b) {
        (None, None) => Order::Equal,
        (None, Some(_)) => Order::Greater,
        (Some(_), None) => Order::Less,
        (Some(x), Some(y)) => {
            let xs: Vec<&str> = x.split('.').collect();
            let ys: Vec<&str> = y.split('.').collect();
            for (x, y) in xs.iter().zip(&ys) {
                let order = compare_identifiers(x, y);
                if order != Order::Equal {
                    return order;
                }
            }
            xs.len().cmp(&ys.len())
        }
    }
}

/// `1.2.3-beta.1+build` → ("1.2.3", Some("beta.1")); a leading `v` is dropped.
fn split_version(version: &str) -> (&str, Option<&str>) {
    let version = version.trim();
    let version = version.strip_prefix('v').unwrap_or(version);
    let version = version.split('+').next().unwrap_or(version);
    match version.split_once('-') {
        Some((core, pre)) => (core, Some(pre)),
        None => (version, None),
    }
}

/// Numbers by value (and before words, as SemVer orders pre-release identifiers), words by text.
fn compare_identifiers(a: &str, b: &str) -> Order {
    match (a.parse::<u64>(), b.parse::<u64>()) {
        (Ok(x), Ok(y)) => x.cmp(&y),
        (Ok(_), Err(_)) => Order::Less,
        (Err(_), Ok(_)) => Order::Greater,
        (Err(_), Err(_)) => a.cmp(b),
    }
}

/// The published plugins that are newer than the installed ones (id, version) and that Flux can
/// run.
pub fn updates<'a>(index: &'a Index, installed: &[(String, String)]) -> Vec<&'a IndexEntry> {
    installed
        .iter()
        .filter_map(|(id, version)| {
            let entry = index.plugin(id)?;
            (entry.compatible() && is_newer(&entry.version, version)).then_some(entry)
        })
        .collect()
}
