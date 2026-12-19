use crate::app::services::memory_report::report::WindowGraphics;

impl WindowGraphics {
    pub fn total(&self) -> u64 {
        self.windows + self.shared
    }
}
