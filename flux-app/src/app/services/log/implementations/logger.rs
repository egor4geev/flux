use std::time::SystemTime;

use log::{Log, Metadata, Record};

use crate::app::services::log::{Logger, line, write_line};

impl Log for Logger {
    fn enabled(&self, metadata: &Metadata) -> bool {
        self.filter
            .get()
            .is_some_and(|filter| metadata.level() <= filter.level(metadata.target()))
    }

    fn log(&self, record: &Record) {
        if self.enabled(record.metadata()) {
            write_line(&line(
                SystemTime::now(),
                record.level(),
                record.target(),
                *record.args(),
            ));
        }
    }

    fn flush(&self) {}
}
