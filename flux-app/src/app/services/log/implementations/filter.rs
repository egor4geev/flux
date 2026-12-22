use log::LevelFilter;

use crate::app::services::log::{Filter, is_flux};

impl Filter {
    /// `FLUX_LOG`: comma-separated `level` (for everything) and `target=level`; what doesn't parse
    /// is skipped.
    pub(in crate::app::services::log) fn parse(spec: &str) -> Filter {
        let mut filter = Filter {
            flux: LevelFilter::Info,
            other: LevelFilter::Warn,
            rules: Vec::new(),
        };
        for part in spec
            .split(',')
            .map(str::trim)
            .filter(|part| !part.is_empty())
        {
            match part.split_once('=') {
                Some((target, level)) => {
                    if let Ok(level) = level.trim().parse::<LevelFilter>() {
                        filter.rules.push((target.trim().to_string(), level));
                    }
                }
                None => {
                    if let Ok(level) = part.parse::<LevelFilter>() {
                        filter.flux = level;
                        filter.other = level;
                    }
                }
            }
        }
        filter
    }

    pub(in crate::app::services::log) fn level(&self, target: &str) -> LevelFilter {
        let rule = self
            .rules
            .iter()
            .filter(|(prefix, _)| {
                target == prefix
                    || target
                        .strip_prefix(prefix.as_str())
                        .is_some_and(|rest| rest.starts_with("::"))
            })
            .max_by_key(|(prefix, _)| prefix.len());
        match rule {
            Some((_, level)) => *level,
            None if is_flux(target) => self.flux,
            None => self.other,
        }
    }

    /// The most verbose level any target gets: `log` skips the records past it cheaply.
    pub(in crate::app::services::log) fn max(&self) -> LevelFilter {
        self.rules
            .iter()
            .map(|(_, level)| *level)
            .chain([self.flux, self.other])
            .max()
            .unwrap_or(LevelFilter::Warn)
    }
}
