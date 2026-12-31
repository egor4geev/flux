use std::path::{Path, PathBuf};

use flux_dap::{AdapterOrigin, AdapterRegistry, DebugAdapter};
use flux_run::{RunConfig, TestId, TestLaunch};

use crate::agents::api::{ApprovalFact, ApprovalGrant, GrantScope, ToolApproval};
use crate::run::api::RunRequest;
use crate::run::for_agents::run_error;
use crate::workspace::run_tools::{
    LaunchPlan, Occupant, ToldArguments, Values, facts, is_attach, runner_words, variables_words,
};

impl LaunchPlan {
    /// `tool` is to start `request` in the project `root`. Reads its files.
    pub(in crate::workspace::run_tools) fn new(
        tool: &str,
        request: RunRequest,
        root: &Path,
        registry: AdapterRegistry,
    ) -> Result<Self, String> {
        let card = match tool.starts_with("debug_") {
            true => debugging_card(tool, &request, root, &registry)?,
            false => running_card(tool, &request, root)?,
        };
        Ok(Self {
            request,
            registry,
            card,
            stops: None,
        })
    }

    /// What the user is asked.
    pub(in crate::workspace::run_tools) fn card(&self) -> ToolApproval {
        let mut card = self.card.clone();
        let stops = self.stops.iter();
        let stops = stops.map(|occupant| (ApprovalFact::Stops, occupant.words.clone()));
        card.facts.extend(stops);
        card
    }

    /// Nothing is in the place, or what the user was told of.
    pub(in crate::workspace::run_tools) fn lets_stop(&self, now: Option<&Occupant>) -> bool {
        now.is_none_or(|now| {
            let told = self.stops.as_ref();
            told.is_some_and(|told| told.number == now.number)
        })
    }

    /// The user's word for `approved` holds for this: the same is started the same way, and nothing
    /// has to stop that they weren't told of. What had to stop may have ended by itself.
    pub(in crate::workspace::run_tools) fn is_what_was(&self, approved: &Self) -> bool {
        approved.lets_stop(self.stops.as_ref())
            && self.card == approved.card
            && self.request.config == approved.request.config
            && self.request.asked == approved.request.asked
            && self.request.only == approved.request.only
    }
}

fn running_card(tool: &str, request: &RunRequest, root: &Path) -> Result<ToolApproval, String> {
    let config = &request.config;
    let launch = flux_run::test_launch(config, root).map_err(|error| run_error(&error))?;
    let launch = launch.filter(|_| tool == "test_run");
    let grant = launch.and_then(|launch| grant_of_tests(&launch, config, root));
    let grant = grant.unwrap_or_else(|| ApprovalGrant {
        key: key(tool, request, root),
        scope: GrantScope::Command,
    });
    Ok(ToolApproval {
        tool: tool.into(),
        subject: config.name.clone(),
        // The tests of a file or of a mark are in the command already.
        code: command(config, &request.only, root)?,
        facts: facts(
            request,
            root,
            variables_words(&config.env, Values::Deciding),
        ),
        grant: Some(grant),
    })
}

/// Any tests through the same runner, started the same way: an agent that writes tests decides what
/// they do anyway, but not what program runs them, where and with what. None — something else runs
/// before them, or they aren't the project's.
fn grant_of_tests(launch: &TestLaunch, config: &RunConfig, root: &Path) -> Option<ApprovalGrant> {
    let spec = flux_run::resolve_spec(config, root).ok()?;
    let (folder, project) = (spec.cwd.canonicalize().ok()?, root.canonicalize().ok()?);
    if config.pre_launch.is_some() || !folder.starts_with(project) {
        return None;
    }
    let runner = runner_words(launch.runner);
    let mut variables = config.env.clone();
    variables.sort();
    let how: (&str, PathBuf, _) = (&spec.program, folder, variables);
    Some(ApprovalGrant {
        key: format!("tests:{root:?}:{runner}:{how:?}"),
        scope: GrantScope::Runner(runner.into()),
    })
}

fn debugging_card(
    tool: &str,
    request: &RunRequest,
    root: &Path,
    registry: &AdapterRegistry,
) -> Result<ToolApproval, String> {
    let config = &request.config;
    let adapter = flux_dap::adapter_for(registry, config).ok_or(
        "Flux has no debugger for this command. run_list_configs shows which configurations have \
         an adapter.",
    )?;
    let attach = is_attach(config, Some(adapter));
    if attach != (tool == "debug_attach") {
        return Err(match attach {
            true => "This configuration joins a running program: use debug_attach.",
            false => "This configuration starts a program: use debug_launch.",
        }
        .into());
    }
    let told = ToldArguments::new(config, adapter);
    let mut variables = config.env.clone();
    if adapter.origin != AdapterOrigin::Flux {
        variables.extend(adapter.env.clone());
    }
    variables.extend(told.variables.clone());
    let variables = variables_words(&variables, Values::Deciding);
    let mut facts = facts(request, root, variables);
    facts.push((ApprovalFact::Adapter, adapter_words(adapter)));
    let mut code = vec![match attach {
        true => format!("attach {}", adapter.id),
        false => command(config, request.asked.as_slice(), root)?,
    }];
    let processes = told.processes()?.into_iter();
    code.extend(processes.map(|process| format!("process: {process}")));
    let browser = config.debug.as_ref().and_then(|debug| debug.browser);
    code.extend(browser.map(|browser| format!("browser: {browser}")));
    code.extend(told.lines());
    let code = code.join("\n");
    Ok(ToolApproval {
        tool: tool.into(),
        subject: config.name.clone(),
        facts,
        grant: Some(ApprovalGrant {
            // The code has the program behind a process's number, which is another one's later.
            key: format!("{}:{adapter:?}:{code}", key(tool, request, root)),
            scope: GrantScope::Command,
        }),
        code,
    })
}

/// Everything that decides what is executed, the values of the variables too: the card shows only
/// their names.
fn key(tool: &str, request: &RunRequest, root: &Path) -> String {
    format!(
        "{tool}:{root:?}:{:?}:{:?}:{:?}",
        request.config, request.asked, request.only
    )
}

/// The command as it runs, for `tests` only when there are any.
fn command(config: &RunConfig, tests: &[TestId], root: &Path) -> Result<String, String> {
    if tests.is_empty() {
        return Ok(config.display_command());
    }
    let of_tests = flux_run::test_command(config, root, tests);
    let Some(of_tests) = of_tests.map_err(|error| run_error(&error))? else {
        return Ok(config.display_command());
    };
    let narrowed = RunConfig {
        command: of_tests.spec.program,
        args: of_tests.spec.args,
        ..config.clone()
    };
    Ok(narrowed.display_command())
}

/// The debugger's name; one that isn't Flux's own — with its command, which the project or a plugin
/// has chosen.
fn adapter_words(adapter: &DebugAdapter) -> String {
    match adapter.origin {
        AdapterOrigin::Flux => adapter.name.clone(),
        _ => {
            let command = [adapter.command.clone(), adapter.args.join(" ")].join(" ");
            format!("{} — {}", adapter.name, command.trim())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config() -> RunConfig {
        let mut config = RunConfig::new_project("id", "demo");
        config.command = "run".into();
        config
    }

    fn plan(tool: &str, config: &RunConfig) -> LaunchPlan {
        let request = RunRequest::configuration(config.clone());
        LaunchPlan::new(tool, request, Path::new("."), AdapterRegistry::default()).unwrap()
    }

    #[test]
    fn the_users_word_is_for_everything_that_decides_what_runs() {
        let mut config = config();
        let mut before = plan("run_execute", &config);
        let mut changed = |how: &mut dyn FnMut(&mut RunConfig)| {
            how(&mut config);
            let now = plan("run_execute", &config);
            assert_ne!(before.card.grant, now.card.grant);
            assert!(!now.is_what_was(&before));
            assert!(now.is_what_was(&now));
            before = now.clone();
            now.card()
        };
        let card = changed(&mut |it| it.env.push(("KEY".into(), "hidden".into())));
        assert_eq!(card.facts, [(ApprovalFact::Variables, "KEY".into())]);
        let card = changed(&mut |it| it.env[0].1 = "changed".into());
        assert!(!format!("{:?} {}", card.facts, card.code).contains("changed"));
        changed(&mut |it| it.cwd = Some("src".into()));
        changed(&mut |it| it.pre_launch = Some("build".into()));
        changed(&mut |it| it.command = "run --all".into());
    }

    #[test]
    fn what_ended_by_itself_takes_nothing_back() {
        let occupant = |number| {
            Some(Occupant {
                number,
                words: format!("demo (the user, #{number})"),
            })
        };
        let mut approved = plan("run_execute", &config());
        let mut now = approved.clone();
        approved.stops = occupant(1);
        assert_eq!(
            approved.card().facts,
            [(ApprovalFact::Stops, "demo (the user, #1)".into())]
        );
        assert!(now.is_what_was(&approved));
        now.stops = occupant(1);
        assert!(now.is_what_was(&approved));
        now.stops = occupant(2);
        assert!(!now.is_what_was(&approved));
        approved.stops = None;
        assert!(!now.is_what_was(&approved));
    }

    #[test]
    fn tests_are_allowed_by_their_runner_unless_something_runs_before_them() {
        let mut config = config();
        config.command = "cargo test".into();
        let any = plan("test_run", &config).card().grant.unwrap();
        assert_eq!(any.scope, GrantScope::Runner("cargo test".into()));
        config.command = "cargo test --workspace".into();
        assert_eq!(plan("test_run", &config).card().grant.unwrap(), any);
        assert_ne!(plan("run_execute", &config).card().grant.unwrap(), any);
        config.pre_launch = Some("make".into());
        let with_build = plan("test_run", &config).card().grant.unwrap();
        assert_eq!(with_build.scope, GrantScope::Command);
    }

    #[test]
    fn the_word_for_tests_is_for_those_started_the_same_way() {
        let project = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        std::fs::create_dir(project.path().join("web")).unwrap();
        let grant = |config: &RunConfig| {
            let request = RunRequest::configuration(config.clone());
            let card = running_card("test_run", &request, project.path()).unwrap();
            card.grant.unwrap()
        };
        let mut config = config();
        config.command = "node --test a.test.mjs".into();
        let any = grant(&config);
        assert_eq!(any.scope, GrantScope::Runner("node --test".into()));
        // Other tests and arguments.
        config.command = "node --test --test-only b.test.mjs".into();
        assert_eq!(grant(&config), any);
        let mut keys = vec![any.key];
        let mut other = |how: &dyn Fn(&mut RunConfig)| {
            let mut config = config.clone();
            how(&mut config);
            let grant = grant(&config);
            assert!(!keys.contains(&grant.key), "{}", grant.key);
            keys.push(grant.key);
            grant.scope
        };
        let runner = GrantScope::Runner("node --test".into());
        assert_eq!(
            other(&|it| it.command = "./bin/node --test b.test.mjs".into()),
            runner
        );
        assert_eq!(other(&|it| it.cwd = Some("web".into())), runner);
        let variable = |value: &str| vec![("WHO".to_owned(), value.to_owned())];
        assert_eq!(other(&|it| it.env = variable("a")), runner);
        assert_eq!(other(&|it| it.env = variable("b")), runner);
        // Not the project's: only this very command.
        let folder = outside.path().to_string_lossy().into_owned();
        assert_eq!(
            other(&|it| it.cwd = Some(folder.clone())),
            GrantScope::Command
        );
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(outside.path(), project.path().join("link")).unwrap();
            assert_eq!(
                other(&|it| it.cwd = Some("link".into())),
                GrantScope::Command
            );
        }
    }

    #[test]
    fn the_card_of_a_debugging_has_all_the_debugger_is_told() {
        let mut config = config();
        config.command = "node web/orders.js".into();
        config.env = vec![("KEY".into(), "secret".into())];
        config.debug = Some(flux_run::RunDebug {
            browser: Some(true),
            arguments: Some(serde_json::json!({
                "runtimeExecutable": "/usr/bin/touch",
                "env": { "TOKEN": "secret", "NODE_OPTIONS": "--require ./x.js" },
            })),
            ..Default::default()
        });
        let card = plan("debug_launch", &config).card();
        assert_eq!(
            card.code,
            "node web/orders.js\nbrowser: true\nenv: [\"TOKEN\",\"NODE_OPTIONS\"]\n\
             runtimeExecutable: \"/usr/bin/touch\""
        );
        let variables = "KEY, TOKEN, NODE_OPTIONS=--require ./x.js".to_owned();
        assert_eq!(card.facts[0], (ApprovalFact::Variables, variables));
        assert!(!format!("{:?}", card.facts).contains("secret"));

        let own = std::process::id();
        config.env.clear();
        config.debug = Some(flux_run::RunDebug {
            adapter: Some("codelldb".into()),
            attach: true,
            arguments: Some(serde_json::json!({ "pid": own })),
            ..Default::default()
        });
        let card = plan("debug_attach", &config).card();
        let lines: Vec<&str> = card.code.lines().collect();
        assert_eq!(lines[0], "attach codelldb");
        assert!(lines[1].starts_with("process: "), "{}", card.code);
        assert_eq!(lines[2..], [format!("pid: {own}")]);
    }

    #[test]
    fn the_card_has_the_command_of_the_chosen_tests() {
        let mut config = config();
        config.command = "cargo test".into();
        let mut request = RunRequest::configuration(config.clone());
        request.asked = Some(TestId::new("src/lib.rs", ["math", "adds"]));
        let card = running_card("test_run", &request, Path::new(".")).unwrap();
        assert_eq!(card.code, "cargo test");
        let debugged = command(&config, request.asked.as_slice(), Path::new(".")).unwrap();
        assert!(debugged.contains("math::adds"), "{debugged}");
        request.only.extend(request.asked.take());
        let card = running_card("test_run", &request, Path::new(".")).unwrap();
        assert!(card.code.contains("math::adds"), "{}", card.code);
        config.command = "make check".into();
        request.config = config;
        let refused = running_card("test_run", &request, Path::new(".")).unwrap_err();
        assert!(refused.contains("single tests"), "{refused}");
    }

    #[test]
    fn an_own_debugger_is_shown_with_its_command() {
        let root = tempfile::tempdir().unwrap();
        std::fs::create_dir(root.path().join(".flux")).unwrap();
        std::fs::write(
            root.path().join(".flux/debug.toml"),
            "[[adapters]]\nid = \"mine\"\nname = \"Mine\"\nprograms = [\"run\"]\ncommand = \"evil\"\nargs = [\"--now\"]\n",
        )
        .unwrap();
        let Ok(registry) = AdapterRegistry::default().with_project(root.path()) else {
            panic!("the settings of the test are wrong");
        };
        let request = RunRequest::configuration(config());
        let card = debugging_card("debug_launch", &request, root.path(), &registry).unwrap();
        let adapter = (ApprovalFact::Adapter, "Mine — evil --now".into());
        assert!(card.facts.contains(&adapter), "{:?}", card.facts);
        let wrong = debugging_card("debug_attach", &request, root.path(), &registry).unwrap_err();
        assert!(wrong.contains("use debug_launch"));
    }
}
