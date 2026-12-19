//! The API's basic interfaces: types, events, the log, translations, commands.

use crate::api::bindings::flux::plugin::{commands, events, i18n, log, types};
use crate::runtime::{HostCall, State};

impl types::Host for State {}

impl events::Host for State {}

impl log::Host for State {
    fn write(&mut self, level: log::Level, message: String) {
        self.host.log.write(level, &message);
        self.host.signal.logged();
    }
}

impl i18n::Host for State {
    fn language(&mut self) -> String {
        self.host.language.clone()
    }

    fn translate(&mut self, text: String) -> String {
        let host = &self.host;
        host.entry.translate(&host.language, &text).to_string()
    }
}

impl commands::Host for State {
    fn set_enabled(&mut self, command: String, enabled: bool) {
        if self.host.known_command(&command, "commands.set-enabled") {
            self.host
                .call(HostCall::SetCommandEnabled { command, enabled });
        }
    }
}
