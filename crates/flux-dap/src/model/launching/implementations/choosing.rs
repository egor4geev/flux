use flux_run::{RunConfig, split_command_line};

use crate::api::DebugAdapter;
use crate::model::adapters::AdapterRegistry;

/// The adapter `config` is debugged with; none — there is nothing to debug in it. A button asks this
/// whenever it is drawn: neither the disk nor the shell is touched.
pub fn adapter_for<'a>(
    adapters: &'a AdapterRegistry,
    config: &RunConfig,
) -> Option<&'a DebugAdapter> {
    if let Some(id) = config.debug.as_ref().and_then(|it| it.adapter.as_deref()) {
        return adapters.get(id);
    }
    let program = match config.args.is_empty() {
        true => split_command_line(&config.command).ok()?.0,
        false => config.command.clone(),
    };
    let name = program_name(&program);
    // A plugin's or a project's before Flux's own.
    let mut last_first = adapters.all().iter().rev();
    last_first.find(|adapter| adapter.programs.iter().any(|known| known == name))
}

/// `python3` of `/usr/bin/python3` and `python3.exe`.
pub(crate) fn program_name(program: &str) -> &str {
    let file = program.rsplit(['/', '\\']).next().unwrap_or(program);
    [".exe", ".cmd", ".bat"]
        .iter()
        .find_map(|end| file.strip_suffix(end))
        .unwrap_or(file)
}

#[cfg(test)]
mod tests {
    use flux_run::RunDebug;

    use super::*;
    use crate::api::AdapterOrigin;

    fn php() -> AdapterRegistry {
        let adapter = DebugAdapter {
            id: "php".into(),
            programs: vec!["php".into()],
            origin: AdapterOrigin::Project,
            ..AdapterRegistry::default().get("debugpy").unwrap().clone()
        };
        AdapterRegistry::default().with([adapter])
    }

    fn chosen(command: &str, debug: Option<RunDebug>) -> Option<String> {
        let mut config = RunConfig::new_project("proj-1", "Server");
        config.command = command.into();
        config.debug = debug;
        adapter_for(&php(), &config).map(|adapter| adapter.id.clone())
    }

    #[test]
    fn the_program_of_the_command_tells_the_adapter() {
        for command in [
            "php index.php",
            "/usr/bin/php -S :80",
            "'C:\\php\\php.exe' a.php",
        ] {
            assert_eq!(chosen(command, None).as_deref(), Some("php"), "{command}");
        }
        assert_eq!(chosen("phpunit tests", None), None);
        assert_eq!(chosen("'unclosed", None), None);
    }

    #[test]
    fn a_configuration_may_name_its_adapter() {
        let named = |id: &str| RunDebug {
            adapter: Some(id.into()),
            ..RunDebug::default()
        };
        let own = chosen("./serve", Some(named("php")));
        assert_eq!(own.as_deref(), Some("php"));
        assert_eq!(chosen("php index.php", Some(named("no-such"))), None);
    }
}
