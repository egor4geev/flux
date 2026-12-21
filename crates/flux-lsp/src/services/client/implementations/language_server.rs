use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::AtomicI64;
use std::sync::mpsc as std_mpsc;
use std::sync::{Arc, Mutex};
use std::{fmt, io, thread};

use flux_platform::process::Background;
use futures::channel::mpsc::{UnboundedReceiver, unbounded};
use futures::channel::oneshot;
use lsp_types::notification::{DidChangeWatchedFiles, Notification};
use lsp_types::request::{DocumentDiagnosticRequest, Request};
use lsp_types::{
    DidChangeWatchedFilesParams, DocumentDiagnosticParams, FileChangeType, FileEvent,
    ServerCapabilities,
};
use serde_json::{Value, json};

use crate::api::ServerEvent;
use crate::config::{self, ServerConfig};
use crate::output::{LogSource, ServerLog};
use crate::position::uri_from_path;
use crate::services::client::{
    Callback, CancelOnDrop, LanguageServer, Phase, ProcessGuard, RequestError, Shared, State,
    initialize_params,
};
use crate::services::transport;
use crate::services::watch::Watchers;

impl fmt::Debug for LanguageServer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LanguageServer")
            .field("name", &self.shared.name)
            .finish_non_exhaustive()
    }
}

impl LanguageServer {
    /// Spawns the server with `root` as the workspace folder and starts `initialize` in the
    /// background (we advertise UTF-16 positions only). Server events arrive on the receiver;
    /// the first one is [`ServerEvent::Initialized`] or [`ServerEvent::Exited`].
    ///
    /// Until then requests fail with [`RequestError::NotReady`] and notifications are queued
    /// (sent right after `initialized`, in order). Fails if the command is not installed
    /// (`ErrorKind::NotFound`) or can't be started.
    pub fn start(
        config: &ServerConfig,
        root: &Path,
    ) -> io::Result<(Self, UnboundedReceiver<ServerEvent>)> {
        let program = config.resolve_command().ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::NotFound,
                format!("{} is not installed", config.command),
            )
        })?;
        // The server runs `cargo`, `go`, `node`: it gets our search path, with Flux's Node.js first
        // for an npm server Flux installed.
        let launch = config::launch(config, root, &program);
        let mut child = Command::new(program)
            .background()
            .args(&launch.args)
            .current_dir(root)
            .env("PATH", &launch.path)
            .envs(&config.env)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        let (Some(stdin), Some(stdout), Some(stderr)) =
            (child.stdin.take(), child.stdout.take(), child.stderr.take())
        else {
            let _ = child.kill();
            return Err(io::Error::other("no pipes to the language server"));
        };

        let log = std::env::var_os("FLUX_LSP_LOG").is_some_and(|v| !v.is_empty() && v != "0");
        let output = Arc::new(ServerLog::new());
        let command = [config.command.as_str()]
            .into_iter()
            .chain(launch.args.iter().map(String::as_str))
            .collect::<Vec<_>>()
            .join(" ");
        output.push(
            LogSource::Flux,
            &format!("started {command} in {}", root.display()),
        );
        let (events, receiver) = unbounded();
        let (writer, messages) = std_mpsc::channel();
        transport::spawn_writer(&config.name, stdin, messages);
        let stderr = transport::spawn_stderr(&config.name, stderr, log, output.clone());
        let shared = Arc::new(Shared {
            name: config.name.clone(),
            settings: Mutex::new(launch.settings),
            root_uri: uri_from_path(root),
            root_name: root
                .file_name()
                .map_or_else(|| root.to_string_lossy(), |name| name.to_string_lossy())
                .into_owned(),
            writer,
            events,
            state: Mutex::new(State {
                phase: Phase::Starting,
                capabilities: None,
                pending: HashMap::new(),
                queued: Vec::new(),
                failure: None,
            }),
            next_id: AtomicI64::new(1),
            child: Mutex::new(Some(child)),
            stderr,
            log,
            output,
            root: root.to_path_buf(),
            watchers: Mutex::new(Watchers::default()),
        });
        let reader = shared.clone();
        let spawned = thread::Builder::new()
            .name(format!("lsp-{}-reader", config.name))
            .spawn(move || reader.read(stdout));
        if let Err(err) = spawned {
            shared.kill();
            return Err(err);
        }

        let params = initialize_params(
            launch.initialization_options.as_ref(),
            root,
            &shared.root_uri,
            &shared.root_name,
        );
        let initialized = shared.clone();
        shared.send_request(
            "initialize",
            params,
            Box::new(move |result| initialized.initialize_answered(result)),
            Phase::Starting,
        );
        let process = Arc::new(ProcessGuard {
            shared: shared.clone(),
        });
        Ok((Self { shared, process }, receiver))
    }

    pub fn name(&self) -> &str {
        &self.shared.name
    }

    /// The server's process id while it runs (the memory report).
    pub fn pid(&self) -> Option<u32> {
        let child = self.shared.child.lock().unwrap_or_else(|e| e.into_inner());
        child.as_ref().map(Child::id)
    }

    /// After [`ServerEvent::Initialized`].
    pub fn capabilities(&self) -> Option<Arc<ServerCapabilities>> {
        self.shared.state().capabilities.clone()
    }

    /// What the server said (stderr, its messages) and what Flux noted about it; it lives on after
    /// the server is gone.
    pub fn log(&self) -> Arc<ServerLog> {
        self.shared.output.clone()
    }

    /// The server registered files to watch (`workspace/didChangeWatchedFiles`).
    pub fn watches_files(&self) -> bool {
        !self.shared.watchers().is_empty()
    }

    /// Whether the server watches this kind of change of `path`.
    pub fn watches(&self, path: &Path, change: FileChangeType) -> bool {
        self.shared
            .watchers()
            .matches(path, change, &self.shared.root)
    }

    /// Files changed on disk: those the server watches go to it in one
    /// `workspace/didChangeWatchedFiles`. How many went.
    pub fn files_changed(&self, changes: &[(PathBuf, FileChangeType)]) -> usize {
        let events: Vec<FileEvent> = {
            let watchers = self.shared.watchers();
            changes
                .iter()
                .filter(|(path, change)| watchers.matches(path, *change, &self.shared.root))
                .map(|(path, change)| FileEvent::new(uri_from_path(path), *change))
                .collect()
        };
        let count = events.len();
        if count > 0 {
            self.notify::<DidChangeWatchedFiles>(DidChangeWatchedFilesParams { changes: events });
        }
        count
    }

    /// Sends a request. Dropping the future before it resolves sends `$/cancelRequest`.
    pub fn request<R: Request>(
        &self,
        params: R::Params,
    ) -> impl Future<Output = Result<R::Result, RequestError>> + Send + use<R> {
        let (sender, receiver) = oneshot::channel();
        let respond: Callback = Box::new(move |result| {
            let _ = sender.send(result);
        });
        let id = match serde_json::to_value(params) {
            Ok(params) => self
                .shared
                .send_request(R::METHOD, params, respond, Phase::Ready),
            Err(err) => {
                respond(Err(RequestError::Decode(err.to_string())));
                None
            }
        };
        let cancel = CancelOnDrop {
            shared: self.shared.clone(),
            id,
        };
        async move {
            let result = receiver.await.unwrap_or(Err(RequestError::Exited));
            drop(cancel);
            serde_json::from_value(result?).map_err(|err| RequestError::Decode(err.to_string()))
        }
    }

    /// `textDocument/diagnostic` (LSP 3.17) of the document `uri`, with the `resultId` of its last
    /// report: the server's problems in it ([`crate::pull`]). Ask only a server that has
    /// `diagnosticProvider`.
    pub fn pull_diagnostics(
        &self,
        uri: lsp_types::Uri,
        previous_result_id: Option<String>,
    ) -> impl Future<Output = Result<crate::pull::Pulled, RequestError>> + Send + use<> {
        let identifier = self
            .capabilities()
            .and_then(|capabilities| crate::pull::provider(&capabilities))
            .flatten();
        let response = self.request::<DocumentDiagnosticRequest>(DocumentDiagnosticParams {
            text_document: lsp_types::TextDocumentIdentifier { uri },
            identifier,
            previous_result_id,
            work_done_progress_params: Default::default(),
            partial_result_params: Default::default(),
        });
        async move { response.await.map(crate::pull::Pulled::from) }
    }

    /// The server has pulled diagnostics (`diagnosticProvider`).
    pub fn pulls_diagnostics(&self) -> bool {
        self.capabilities()
            .is_some_and(|capabilities| crate::pull::provider(&capabilities).is_some())
    }

    /// The user changed the server's settings (part 10.5): `workspace/configuration` is answered
    /// with `settings` from now on, and `workspace/didChangeConfiguration` tells the server — one
    /// that pulls its settings (rust-analyzer, pyright, gopls) asks again, one that takes them
    /// pushed finds them in it.
    pub fn set_settings(&self, settings: Value) {
        *self.shared.settings.lock().unwrap() = settings.clone();
        self.shared.notify(
            "workspace/didChangeConfiguration",
            json!({ "settings": settings }),
        );
    }

    /// Sends a notification; before initialization it is queued, after exit it is dropped.
    pub fn notify<N: Notification>(&self, params: N::Params) {
        match serde_json::to_value(params) {
            Ok(params) => self.shared.notify(N::METHOD, params),
            Err(err) => eprintln!("flux-lsp: can't encode {}: {err}", N::METHOD),
        }
    }

    /// `shutdown` + `exit`; kills the process if it doesn't exit within a second or two. Starts
    /// right away, even if the future is never awaited; it resolves when the process is gone.
    pub fn shutdown(&self) -> impl Future<Output = ()> + Send + use<> {
        let (done, finished) = oneshot::channel();
        let shared = self.shared.clone();
        // The process stays ours until the shutdown is over, even if every handle is dropped.
        let process = self.process.clone();
        let spawned = thread::Builder::new()
            .name(format!("lsp-{}-shutdown", self.shared.name))
            .spawn(move || {
                shared.shutdown();
                drop(process);
                let _ = done.send(());
            });
        if spawned.is_err() {
            self.shared.kill();
        }
        async move {
            let _ = finished.await;
        }
    }
}
