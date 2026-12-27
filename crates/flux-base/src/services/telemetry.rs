//! Typed, opt-in local usage counters. No free-form fields cross the queue.
mod enums {
    pub mod metric;
}
mod traits {
    pub mod telemetry_sink;
}
mod structs {
    pub(super) mod batch;
    pub(super) mod client;
    pub(super) mod event;
}
mod implementations {
    pub(super) mod client;
    mod delivery;
    mod queue;
}
pub use enums::metric::Metric;
pub use implementations::client::{activity, init, record};
use structs::{batch::Batch, client::Client, event::Event};
pub use traits::telemetry_sink::TelemetrySink;
