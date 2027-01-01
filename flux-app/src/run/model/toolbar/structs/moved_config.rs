use flux_run::RunConfig;

/// A configuration that was saved: its id goes by its place in the file and its name may be another
/// now, so whoever remembers it as it `was` needs this to find it.
#[derive(Clone, Debug)]
pub(crate) struct MovedConfig {
    pub(crate) was: RunConfig,
    pub(crate) now: RunConfig,
}
