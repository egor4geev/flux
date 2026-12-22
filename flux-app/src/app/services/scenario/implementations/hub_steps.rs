use std::time::Duration;

use gpui::AsyncApp;

use crate::app::services::scenario::STEP_PAUSE;

pub(in crate::app::services::scenario) fn hub_step(step: &str, cx: &mut AsyncApp) -> Duration {
    use flux_plugin::claude_remote::{
        AwakeMode, NewSession, RemoteAnswer, RemoteCall, RemoteMode, RemoteReply, RequestKind,
    };
    let words = |text: &str| text.replace('+', " ");
    let parts: Vec<&str> = step.splitn(3, ':').collect();
    let name = parts[0].to_string();
    let arg = |index: usize| parts.get(index).copied().unwrap_or("");
    // The n-th session of `hub:sessions`, or an id; with its request.
    let session = |n: &str,
                   cx: &mut AsyncApp|
     -> Option<(String, Option<flux_plugin::claude_remote::RemoteRequest>)> {
        let replies = cx
            .update(|cx| crate::agents::hub::scenario_call(RemoteCall::Sessions, cx))
            .ok()?;
        let Ok(RemoteReply::Sessions(sessions)) = replies.try_recv() else {
            return None;
        };
        match n.parse::<usize>() {
            Ok(index) => sessions
                .get(index.checked_sub(1)?)
                .map(|session| (session.id.clone(), session.request.clone())),
            Err(_) => Some((
                n.to_string(),
                sessions
                    .iter()
                    .find(|session| session.id == n)
                    .and_then(|session| session.request.clone()),
            )),
        }
    };
    let (id, request) = match name.as_str() {
        "sessions" | "limits" | "region" | "projects" | "awake" | "system" | "new" => {
            (String::new(), None)
        }
        _ => match session(arg(1), cx) {
            Some(found) => found,
            None => {
                println!("HUB {step} -> no such session");
                return STEP_PAUSE;
            }
        },
    };
    let rest = arg(2);
    if name == "action" {
        let (plugin, action) = rest.split_once('/').unwrap_or((rest, ""));
        crate::agents::hub::run_action(plugin, id, action.to_string());
        println!("HUB {step} -> sent");
        return STEP_PAUSE;
    }
    let turn = rest.parse::<u32>().ok();
    let call = match name.as_str() {
        "sessions" => RemoteCall::Sessions,
        "transcript" => RemoteCall::Transcript {
            session: id,
            count: rest.parse().unwrap_or(10),
        },
        "send" => RemoteCall::Send {
            session: id,
            text: words(rest),
            images: Vec::new(),
        },
        "interrupt" => RemoteCall::Interrupt { session: id },
        "rename" => RemoteCall::Rename {
            session: id,
            title: words(rest),
        },
        "close" => RemoteCall::Close { session: id },
        "mode" => RemoteCall::SetMode {
            session: id,
            mode: match rest {
                "ask" => RemoteMode::Ask,
                "edits" => RemoteMode::AcceptEdits,
                "plan" => RemoteMode::Plan,
                "bypass" => RemoteMode::Bypass,
                _ => RemoteMode::Other,
            },
        },
        "answer" => {
            let Some(request) = request else {
                println!("HUB {step} -> no request");
                return STEP_PAUSE;
            };
            let (kind, text) = rest.split_once(':').unwrap_or((rest, ""));
            let answer = match kind {
                "allow" => RemoteAnswer::Allow {
                    choice: (!text.is_empty()).then(|| text.to_string()),
                },
                "deny" => RemoteAnswer::Deny {
                    message: words(text),
                },
                "plan-edits" => RemoteAnswer::ApprovePlan { accept_edits: true },
                "plan-ask" => RemoteAnswer::ApprovePlan {
                    accept_edits: false,
                },
                "keep" => RemoteAnswer::KeepPlanning(words(text)),
                numbers => {
                    let RequestKind::Questions(questions) = &request.kind else {
                        println!("HUB {step} -> not questions");
                        return STEP_PAUSE;
                    };
                    RemoteAnswer::Answers(
                        numbers
                            .split('/')
                            .zip(questions)
                            .map(|(picked, question)| {
                                picked
                                    .split(',')
                                    .filter_map(|n| n.parse::<usize>().ok()?.checked_sub(1))
                                    .filter_map(|n| question.options.get(n))
                                    .map(|(label, _)| label.clone())
                                    .collect()
                            })
                            .collect(),
                    )
                }
            };
            RemoteCall::Answer {
                session: id,
                request: request.id,
                answer,
            }
        }
        "new" => {
            let (project, prompt) = step["new:".len()..]
                .rsplit_once(':')
                .unwrap_or((&step["new:".len()..], ""));
            RemoteCall::NewSession(NewSession {
                agent: None,
                project: project.to_string(),
                title: None,
                prompt: (!prompt.is_empty()).then(|| words(prompt)),
                attachments: Vec::new(),
                images: Vec::new(),
                mode: RemoteMode::Ask,
            })
        }
        "diff" => RemoteCall::TurnDiff { session: id, turn },
        "check-rollback" => RemoteCall::CheckRollback { session: id, turn },
        "rollback" => RemoteCall::Rollback { session: id, turn },
        "limits" => RemoteCall::Limits { agent: None },
        "region" => RemoteCall::Region {
            agent: None,
            again: arg(1) == "again",
        },
        "projects" => RemoteCall::Projects,
        "awake" => RemoteCall::SetAwake(match arg(1) {
            "always" => AwakeMode::Always,
            "power" => AwakeMode::OnPower,
            _ => AwakeMode::Off,
        }),
        "system" => RemoteCall::System,
        _ => {
            println!("HUB {step} -> unknown call");
            return STEP_PAUSE;
        }
    };
    let Ok(replies) = cx.update(|cx| crate::agents::hub::scenario_call(call, cx)) else {
        return STEP_PAUSE;
    };
    let step = step.to_string();
    cx.spawn(async move |cx| {
        for _ in 0..300 {
            if let Ok(reply) = replies.try_recv() {
                println!("HUB {step} {reply:?}");
                return;
            }
            cx.background_executor()
                .timer(Duration::from_millis(100))
                .await;
        }
        println!("HUB {step} -> no reply");
    })
    .detach();
    STEP_PAUSE
}
