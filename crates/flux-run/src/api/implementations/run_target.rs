use crate::{RunConfig, RunLanguage, RunTarget, TargetKind};
impl RunTarget {
    /// A saved Rust module should pick up new tests on the next run.
    pub fn configuration_to_save(&self) -> RunConfig {
        let mut config = self.config.clone();
        if self.kind == TargetKind::Suite
            && config.language == RunLanguage::Rust
            && let Some(test) = &self.test
            && !test.path.is_empty()
            && let Some(i) = config.args.windows(2).position(|w| w == ["--", "--exact"])
        {
            config.args.truncate(i + 1);
            config.args.push(format!("{}::", test.path.join("::")));
        }
        config
    }
}
