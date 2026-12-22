//! The newest release of a channel.
//!
//! - Stable: `https://github.com/egor4geev/flux/releases/latest/download/latest.json` — GitHub's
//!   "latest" is the newest release that isn't a pre-release; a redirect to the asset, no API
//!   (whose limit is 60 requests an hour per address).
//! - Beta: the API's list of releases (`/repos/…/releases?per_page=20`), the newest version among
//!   them, published (not drafts), with a `latest.json` asset; that asset is read.
//!
//! `FLUX_UPDATE_FEED` — a `latest.json` to read instead, for both channels (`file://…`,
//! `http://127.0.0.1:…/latest.json`): manual checks and scenarios.

/// The enums, one per file.
mod enums {
    pub(super) mod check_error;
}
/// The code: the error's text and conversions, the lookup of a release, the Beta channel's list.
mod implementations {
    pub(super) mod beta_releases;
    mod check_error;
    pub(super) mod release_lookup;
}

pub use crate::api::Release;
pub use enums::check_error::CheckError;
use implementations::beta_releases::newest_asset_url;
use implementations::release_lookup::MAX_JSON;
pub use implementations::release_lookup::latest;
