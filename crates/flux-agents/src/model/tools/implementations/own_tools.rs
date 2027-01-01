use crate::model::tools::implementations::{board_specs, subagent_tools};
use crate::model::tools::{REMOTE_PHOTO, is_debug_tool, is_run_tool, specs};

/// A tool of Flux itself, by the name its server lists it under; anything else there is a plugin's.
pub(crate) fn is_own_tool(name: &str) -> bool {
    name == REMOTE_PHOTO
        || runs_in_window(name)
        || subagent_tools::NAMES.contains(&name)
        || board_specs::NAMES.contains(&name)
        || specs().iter().any(|spec| spec.name == name)
}

/// A tool that runs or debugs the project in the window: only a chat with the user has them.
pub(crate) fn runs_in_window(name: &str) -> bool {
    is_run_tool(name) || is_debug_tool(name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::session::SessionOrigin;
    use crate::model::tools::implementations::debug_specs::DEBUG_NAMES;
    use crate::model::tools::implementations::run_specs::RUN_NAMES;
    use crate::model::tools::specs_for;

    #[test]
    fn every_tool_a_chat_gets_is_known_as_flux_own() {
        for spec in specs_for(&SessionOrigin::User) {
            assert!(is_own_tool(&spec.name), "{}", spec.name);
        }
        assert!(!is_own_tool("yandex_get_task"));
    }

    #[test]
    fn what_runs_and_debugs_asks_the_user_through_flux() {
        let specs = specs_for(&SessionOrigin::User);
        let ours: Vec<_> = specs
            .iter()
            .filter(|spec| runs_in_window(&spec.name))
            .collect();
        assert_eq!(ours.len(), RUN_NAMES.len() + DEBUG_NAMES.len());
        for spec in ours {
            assert_ne!(spec.read_only, spec.self_confirm, "{}", spec.name);
            let schema = &spec.input_schema;
            assert_eq!(schema["additionalProperties"], false, "{}", spec.name);
            for name in schema["required"].as_array().unwrap() {
                assert!(schema["properties"][name.as_str().unwrap()].is_object());
            }
        }
        let reads = |name: &str| specs.iter().any(|spec| spec.name == name && spec.read_only);
        for name in [
            "run_list_configs",
            "run_get_output",
            "debug_get_stack_trace",
            "debug_get_scopes_and_locals",
            "debug_get_output",
        ] {
            assert!(reads(name), "{name}");
        }
        for name in [
            "run_execute",
            "test_run",
            "debug_launch",
            "debug_attach",
            "debug_evaluate",
        ] {
            assert!(!reads(name), "{name}");
        }
    }
}
