use std::path::PathBuf;
use std::time::{Duration, Instant};

use flux_agent::ToolOutput;
use futures::future::{Either, select};
use gpui::{App, AsyncWindowContext, BackgroundExecutor, Context, EntityId, Task, Window};
use serde_json::Value;

use crate::agents::api::{ApprovalRefusal, ToolApproval};
use crate::agents::tools::{MAX_ANSWER_BYTES, MAX_WAIT_SECONDS};
use crate::workspace::run_tools::Call;
use crate::workspace::{Workspace, debug_tools};

/// An agent that gives a call up after a time is answered this much earlier: what a call does after
/// the user's answer besides waiting takes some seconds too.
const BEFORE_THE_LIMIT: Duration = Duration::from_secs(10);

const NO_ANSWER: &str = "The user hasn't answered yet, and your calls can't wait any longer. \
    Nothing ran, and the question is gone. If it is still needed, make the same call again.";
const CANCELED: &str = "The call was cancelled.";
const NO_CHAT: &str = "The chat is closed.";
const NO_PROJECT: &str =
    "The window's project has changed or its chat is closed: the call is over.";

/// Runs a tool that runs or debugs the project.
pub(in crate::workspace) fn call(
    workspace: &mut Workspace,
    caller: EntityId,
    request: &str,
    tool: &str,
    input: &Value,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) -> Result<Task<ToolOutput>, String> {
    let root = workspace
        .root()
        .ok_or("The window has no project. Use your shell in the chat's folder.")?;
    let chat = workspace.claude.read(cx).session(caller);
    let chat = chat.ok_or(NO_CHAT)?.clone();
    let folder = chat.read(cx).model().info.cwd.clone();
    let limit = chat.read(cx).tool_call_limit();
    let withdrawn = chat.update(cx, |chat, _| chat.window_call(request));
    let call = Call {
        workspace: cx.weak_entity(),
        caller,
        request: request.into(),
        tool: tool.into(),
        input: input.clone(),
        root: root.to_owned(),
        ends: limit.map(|limit| Instant::now() + time_for_call(limit)),
    };
    Ok(cx.spawn_in(window, async move |_, cx| {
        let answer = std::pin::pin!(call.answer(folder, cx));
        match select(withdrawn, answer).await {
            Either::Left(_) => ToolOutput::error(CANCELED),
            Either::Right((Ok(text), _)) => ToolOutput::text(plain(&text)),
            Either::Right((Err(text), _)) => ToolOutput::error(plain(&text)),
        }
    }))
}

/// How long a call may take when its agent waits for `limit`.
fn time_for_call(limit: Duration) -> Duration {
    // A scenario can't wait for minutes.
    #[cfg(feature = "scenario")]
    if let Some(seconds) = std::env::var("FLUX_SCENARIO_CALL_SECONDS")
        .ok()
        .and_then(|seconds| seconds.parse().ok())
    {
        return Duration::from_secs(seconds);
    }
    limit.saturating_sub(BEFORE_THE_LIMIT)
}

/// Without the styles of a terminal, whatever a name or a value has in it, and no longer than an
/// answer may be.
fn plain(text: &str) -> String {
    let mut text = flux_run::clean(text, false);
    text.truncate(text.floor_char_boundary(MAX_ANSWER_BYTES));
    text
}

impl Call {
    /// `folder` — the chat's.
    async fn answer(&self, folder: PathBuf, cx: &mut AsyncWindowContext) -> Result<String, String> {
        self.check_folder(folder, cx).await?;
        match self.tool.as_str() {
            "run_list_configs" => self.list(cx).await,
            "run_execute" | "test_run" | "debug_launch" | "debug_attach" => self.launch(cx).await,
            "run_get_output" => self.read_output(cx).await,
            "run_stop" => self.stop_run(cx).await,
            _ => debug_tools::answer(self, cx).await,
        }
    }

    /// The tools are about the project of the window: a chat of another folder would get another
    /// project's programs.
    async fn check_folder(
        &self,
        folder: PathBuf,
        cx: &mut AsyncWindowContext,
    ) -> Result<(), String> {
        let root = self.root.clone();
        let checking = cx.background_executor().spawn(async move {
            let same = match (folder.canonicalize(), root.canonicalize()) {
                (Ok(folder), Ok(root)) => folder == root,
                _ => false,
            };
            match same {
                true => Ok(()),
                false => Err(format!(
                    "These tools work with the project of the window, {}, and this chat is in {}. \
                     Use your shell there.",
                    root.display(),
                    folder.display()
                )),
            }
        });
        checking.await
    }

    /// Asks the window; an error when it is closed or has nothing to do with the call any more.
    pub(in crate::workspace) fn update<T>(
        &self,
        cx: &mut AsyncWindowContext,
        ask: impl FnOnce(&mut Workspace, &mut Window, &mut Context<Workspace>) -> Result<T, String>,
    ) -> Result<T, String> {
        let answer = self.workspace.update_in(cx, |workspace, window, cx| {
            let here = workspace.root() == Some(self.root.as_path());
            if !here || workspace.claude.read(cx).session(self.caller).is_none() {
                return Err(NO_PROJECT.into());
            }
            ask(workspace, window, cx)
        });
        answer.unwrap_or_else(|_| Err("The window is closed.".into()))
    }

    /// Whose a run or a debugging is, for this agent.
    pub(in crate::workspace) fn owner(&self, agent: Option<EntityId>) -> &'static str {
        match agent {
            Some(agent) if agent == self.caller => "you",
            Some(_) => "another agent",
            None => "the user",
        }
    }

    /// When to answer at the latest, from now: `wait_seconds`, or so many when they aren't given,
    /// but not after the agent has given the call up.
    pub(in crate::workspace) fn deadline(&self, seconds: u64) -> Instant {
        let given = self.input["wait_seconds"].as_u64();
        let seconds = given.unwrap_or(seconds).min(MAX_WAIT_SECONDS);
        let end = Instant::now() + Duration::from_secs(seconds);
        self.ends.map_or(end, |ends| end.min(ends))
    }

    /// What `work` comes to, unless the agent gives the call up before.
    pub(in crate::workspace) async fn in_time<T>(
        &self,
        work: impl Future<Output = T>,
        executor: &BackgroundExecutor,
    ) -> Option<T> {
        let Some(ends) = self.ends else {
            return Some(work.await);
        };
        let timer = executor.timer(ends.saturating_duration_since(Instant::now()));
        match select(std::pin::pin!(work), timer).await {
            Either::Left((done, _)) => Some(done),
            Either::Right(_) => None,
        }
    }

    pub(in crate::workspace) fn offset(&self) -> Option<usize> {
        self.input["offset"].as_u64().map(|offset| offset as usize)
    }

    /// The chat may have read somebody else's text since the user's answer.
    pub(in crate::workspace) fn check_chat(
        &self,
        workspace: &Workspace,
        cx: &App,
    ) -> Result<(), String> {
        let chat = workspace.claude.read(cx).session(self.caller);
        match chat.ok_or(NO_CHAT)?.read(cx).taint() {
            Some(source) => Err(ApprovalRefusal::Tainted(source.clone()).for_agent()),
            None => Ok(()),
        }
    }

    /// Asks the user, unless they have answered already. The question goes when the agent has given
    /// the call up, whether it says so or not.
    pub(in crate::workspace) async fn approve(
        &self,
        card: ToolApproval,
        cx: &mut AsyncWindowContext,
    ) -> Result<(), String> {
        let answer = self.update(cx, |workspace, _, cx| {
            let chat = workspace.claude.read(cx).session(self.caller);
            let chat = chat.ok_or(NO_CHAT)?.clone();
            Ok(chat.update(cx, |chat, cx| chat.approve_tool(&self.request, card, cx)))
        })?;
        let executor = cx.background_executor().clone();
        let Some(answer) = self.in_time(answer, &executor).await else {
            self.update(cx, |workspace, _, cx| {
                let chat = workspace.claude.read(cx).session(self.caller);
                let chat = chat.ok_or(NO_CHAT)?.clone();
                chat.update(cx, |chat, cx| chat.withdraw_question(&self.request, cx));
                Ok(())
            })?;
            return Err(NO_ANSWER.into());
        };
        match answer {
            Ok(Ok(())) => Ok(()),
            Ok(Err(refusal)) => Err(refusal.for_agent()),
            Err(_) => Err(ApprovalRefusal::Withdrawn.for_agent()),
        }
    }
}
