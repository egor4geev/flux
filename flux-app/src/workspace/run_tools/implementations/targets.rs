use std::path::PathBuf;

use gpui::AsyncWindowContext;

use crate::run::api::RunRequest;
use crate::run::for_agents::{attach_request, test_target};
use crate::workspace::run_tools::Call;
use crate::workspace::run_tools::implementations::reading::no_run;

const TARGETS: [&str; 4] = ["config_id", "path", "failed_of", "adapter"];

impl Call {
    /// What the call asks to start. Its configuration is read anew: the window may not know yet that
    /// its file has changed.
    pub(super) async fn target(&self, cx: &mut AsyncWindowContext) -> Result<RunRequest, String> {
        let given = |key: &str| self.input.get(key).is_some();
        if TARGETS.iter().filter(|key| given(key)).count() != 1 {
            return Err(format!(
                "Say what to start by exactly one of {}.",
                self.own_targets()
            ));
        }
        if given("test") && !given("path") {
            return Err("test names a test of a file: supply path with it.".into());
        }
        if given("adapter") {
            return attach_request(&self.input);
        }
        if ["host", "port", "process_id"].iter().any(|key| given(key)) {
            return Err("host, port and process_id go with adapter, not with config_id.".into());
        }
        if let Some(run) = self.input["failed_of"].as_u64() {
            return self.failed_of(run, cx).await;
        }
        if given("path") {
            return self.tests_of_file(cx).await;
        }
        let wanted = self.input["config_id"].as_str().unwrap_or_default();
        let (root, id) = (self.root.clone(), wanted.to_string());
        let looking = cx.background_executor().spawn(async move {
            let configs = flux_run::load_all(&root);
            configs.into_iter().find(|config| config.id == id)
        });
        let config = looking.await.ok_or_else(|| {
            format!("There is no configuration {wanted}. run_list_configs has their ids.")
        })?;
        Ok(RunRequest::configuration(config))
    }

    fn own_targets(&self) -> &'static str {
        match self.tool.as_str() {
            "test_run" => "config_id, path (with test for one of its tests) and failed_of",
            "debug_launch" => "config_id and path with test",
            "debug_attach" => "config_id and adapter",
            _ => "config_id",
        }
    }

    /// The tests that failed in a run which is over.
    async fn failed_of(
        &self,
        serial: u64,
        cx: &mut AsyncWindowContext,
    ) -> Result<RunRequest, String> {
        let request = self.update(cx, |workspace, _, cx| {
            let panel = workspace.run.panel.read(cx);
            let run = panel.tabs().run(serial);
            let run = run.ok_or_else(|| no_run(serial))?;
            if run.is_active() {
                return Err(format!(
                    "Run {serial} goes on. Wait for its end with run_get_output."
                ));
            }
            let tests = run.tests.as_ref();
            let failed = tests.map(|tests| tests.failed()).unwrap_or_default();
            if failed.is_empty() {
                return Err(format!("No test of run {serial} failed."));
            }
            if !tests.is_some_and(|tests| tests.can_rerun_failed()) {
                return Err(format!(
                    "Flux can't run single tests of run {serial}: run all of it by its config_id."
                ));
            }
            Ok(RunRequest {
                only: failed,
                asked: None,
                ..run.request.clone()
            })
        })?;
        if request.from_mark {
            return Ok(request);
        }
        let root = self.root.clone();
        let checking = cx.background_executor().spawn(async move {
            let as_it_was = flux_run::load_all(&root).contains(&request.config);
            as_it_was.then_some(request)
        });
        checking.await.ok_or_else(|| {
            "The configuration has changed since that run. Run it by its config_id.".into()
        })
    }

    /// The tests of the file `path`, or the one that `test` names.
    async fn tests_of_file(&self, cx: &mut AsyncWindowContext) -> Result<RunRequest, String> {
        let test = self.input["test"].as_str().map(str::to_owned);
        if self.tool == "debug_launch" && test.is_none() {
            return Err("One test is debugged at a time: supply test with path.".into());
        }
        let path = self.path(cx).await?;
        let root = self.root.clone();
        let detecting = cx.background_executor().spawn(async move {
            let text = std::fs::read_to_string(&path)
                .map_err(|error| format!("The file can't be read: {error}."))?;
            test_target(&root, &path, &text, test.as_deref()).map(RunRequest::mark)
        });
        detecting.await
    }

    /// The file `path` of the call: one of the project, wherever its links lead.
    pub(in crate::workspace) async fn path(
        &self,
        cx: &mut AsyncWindowContext,
    ) -> Result<PathBuf, String> {
        let given = self.input["path"]
            .as_str()
            .ok_or("Supply path.")?
            .to_string();
        let root = self.root.clone();
        let finding = cx.background_executor().spawn(async move {
            let missing = || format!("There is no file {given} in the project.");
            let real = root.join(&given).canonicalize().map_err(|_| missing())?;
            let real_root = root.canonicalize().map_err(|_| missing())?;
            match real.strip_prefix(&real_root) {
                Ok(inside) if real.is_file() => Ok(root.join(inside)),
                Ok(_) => Err(missing()),
                Err(_) => Err(format!("{given} is outside the project.")),
            }
        });
        finding.await
    }
}
