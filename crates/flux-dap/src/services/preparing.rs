//! From the click to the adapter's process: all a session does before it can start.

mod implementations {
    pub(super) mod custom;
    pub(super) mod preparation;
    pub(super) mod programs;
}

use implementations::custom::custom;
pub use implementations::preparation::prepare;
use implementations::programs::{free_port, program_in};
