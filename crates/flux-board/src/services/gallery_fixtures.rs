//! Scenario and test fixtures for the board gallery (never compiled in regular builds).

mod structs {
    pub(super) mod fixture_snapshot_loader;
}
mod implementations {
    pub(super) mod boards;
    pub(super) mod fixture_snapshot_loader;
}

pub use implementations::boards::{DEMO_NOW_UNIX, demo_boards, stress_boards};
pub use structs::fixture_snapshot_loader::FixtureSnapshotLoader;
