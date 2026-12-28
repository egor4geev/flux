//! Public HTTP and wire contracts for `flux-telemetry-server`.

mod enums {
    pub(super) mod arch;
    pub(super) mod event_kind;
    pub(super) mod operating_system;
}

mod structs {
    pub(super) mod agent_totals;
    pub(super) mod arch_count;
    pub(super) mod board_totals;
    pub(super) mod cohort_retention;
    pub(super) mod daily_feature_point;
    pub(super) mod daily_overview_point;
    pub(super) mod error_totals;
    pub(super) mod event_batch;
    pub(super) mod event_item;
    pub(super) mod feature_totals;
    pub(super) mod features_response;
    pub(super) mod flow_totals;
    pub(super) mod health_response;
    pub(super) mod ingest_response;
    pub(super) mod os_count;
    pub(super) mod other_feature_totals;
    pub(super) mod overview_response;
    pub(super) mod overview_summary;
    pub(super) mod retention_response;
    pub(super) mod time_bucket_totals;
    pub(super) mod version_count;
}

pub use enums::arch::Arch;
pub use enums::event_kind::EventKind;
pub use enums::operating_system::OperatingSystem;
pub use structs::agent_totals::AgentTotals;
pub use structs::arch_count::ArchCount;
pub use structs::board_totals::BoardTotals;
pub use structs::cohort_retention::CohortRetention;
pub use structs::daily_feature_point::DailyFeaturePoint;
pub use structs::daily_overview_point::DailyOverviewPoint;
pub use structs::error_totals::ErrorTotals;
pub use structs::event_batch::EventBatch;
pub use structs::event_item::EventItem;
pub use structs::feature_totals::FeatureTotals;
pub use structs::features_response::FeaturesResponse;
pub use structs::flow_totals::FlowTotals;
pub use structs::health_response::HealthResponse;
pub use structs::ingest_response::IngestResponse;
pub use structs::os_count::OsCount;
pub use structs::other_feature_totals::OtherFeatureTotals;
pub use structs::overview_response::OverviewResponse;
pub use structs::overview_summary::OverviewSummary;
pub use structs::retention_response::RetentionResponse;
pub use structs::time_bucket_totals::TimeBucketTotals;
pub use structs::version_count::VersionCount;
