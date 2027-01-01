//! The variables of a call. The debugger is asked past the panel: what the user has opened there
//! stays open, what they haven't stays closed.

use std::time::Duration;

use flux_dap::{DebugCommand, DebugEvent, FrameId, Scope, Variable};
use futures::future::{Either, select};
use gpui::AsyncWindowContext;

use crate::agents::tools::{AnswerPage, MAX_ANSWER_BYTES, MAX_VALUE_DEPTH};
use crate::debug::for_agents::{ValueParts, ValueTree};
use crate::workspace::debug_tools::{MOVED, read_session};
use crate::workspace::run_tools::Call;

/// `debug_get_scopes_and_locals`.
pub(super) async fn variables(
    call: &Call,
    time: Duration,
    cx: &mut AsyncWindowContext,
) -> Result<String, String> {
    let timer = cx.background_executor().timer(time);
    let reading = std::pin::pin!(read(call, cx));
    match select(reading, timer).await {
        Either::Left((answer, _)) => answer,
        Either::Right(_) => Err(format!(
            "The debugger didn't answer in {} seconds. Ask for less: one variable, or a smaller \
             depth.",
            time.as_secs()
        )),
    }
}

async fn read(call: &Call, cx: &mut AsyncWindowContext) -> Result<String, String> {
    let (number, frame) = read_session(call, cx, |session| {
        let frame = session.call_to_read(call.input["frame_id"].as_u64())?;
        Ok((session.number(), frame))
    })?;
    let path: Vec<&str> = call.input["variable"]
        .as_array()
        .map(|path| path.iter().filter_map(|name| name.as_str()).collect())
        .unwrap_or_default();
    let DebugEvent::Scopes { scopes, .. } = ask(call, DebugCommand::Scopes(frame), cx).await?
    else {
        return Err(MOVED.into());
    };
    let offset = call.offset().unwrap_or(0);
    let mut tree = ValueTree::new(offset.saturating_add(MAX_ANSWER_BYTES));
    match path.split_first() {
        None => {
            for scope in scopes {
                // Hundreds of names nobody here has given.
                if scope.costly {
                    tree.line(&format!(
                        "scope: {} (not read: open it with variable [{:?}])",
                        scope.name, scope.name
                    ));
                    continue;
                }
                read_scope(call, &scope, &mut tree, cx).await?;
                if tree.is_full() {
                    break;
                }
            }
        }
        Some((name, path)) => {
            let scope = scopes.iter().find(|scope| scope.name == *name);
            let scope = scope.ok_or_else(|| {
                let names: Vec<String> = scopes.iter().map(|it| format!("{:?}", it.name)).collect();
                format!(
                    "variable begins with a scope, and there is no {name:?}. There are: {}.",
                    names.join(", ")
                )
            })?;
            match path {
                [] => read_scope(call, scope, &mut tree, cx).await?,
                path => read_one(call, scope, path, &mut tree, cx).await?,
            }
        }
    }
    check_place(call, number, frame, cx)?;
    let mut head = format!("frame_id: {}", frame.0);
    if tree.internal() > 0 {
        head.push_str(&format!(
            "\nnote: internal members (methods, prototypes) are left out: {}",
            tree.internal()
        ));
    }
    Ok(AnswerPage {
        head: &head,
        text: &flux_run::clean(tree.text(), false),
        offset: Some(offset),
        ..AnswerPage::default()
    }
    .write())
}

fn parts_of(scope: &Scope, call: &Call) -> ValueParts {
    ValueParts {
        of: scope.variables,
        indexed: None,
        from: 0,
        name: String::new(),
        levels: depth(call),
    }
}

async fn read_scope(
    call: &Call,
    scope: &Scope,
    tree: &mut ValueTree,
    cx: &mut AsyncWindowContext,
) -> Result<(), String> {
    tree.line(&format!("scope: {}", scope.name));
    tree.open(parts_of(scope, call));
    fill(call, tree, cx).await
}

/// One variable of the scope, by its names from there down, with its parts.
async fn read_one(
    call: &Call,
    scope: &Scope,
    path: &[&str],
    tree: &mut ValueTree,
    cx: &mut AsyncWindowContext,
) -> Result<(), String> {
    let mut parts = parts_of(scope, call);
    let mut parent = scope.name.clone();
    let (last, above) = path.split_last().ok_or(MOVED)?;
    for name in above {
        let variable = find(call, &parts, name, &parent, cx).await?;
        if variable.lazy {
            return Err(format!(
                "{name} is a getter: opening it runs code of the program. Use debug_evaluate."
            ));
        }
        let of = variable
            .children
            .ok_or_else(|| format!("{name} has no parts: it is {}.", variable.value))?;
        parent = variable.name;
        parts = ValueParts {
            of,
            indexed: variable.indexed,
            ..parts
        };
    }
    let variable = find(call, &parts, last, &parent, cx).await?;
    tree.line(&format!("scope: {}", scope.name));
    tree.write(variable, &above.join("."), depth(call));
    fill(call, tree, cx).await
}

/// The part `name` of `parent`.
async fn find(
    call: &Call,
    parts: &ValueParts,
    name: &str,
    parent: &str,
    cx: &mut AsyncWindowContext,
) -> Result<Variable, String> {
    let bare = |name: &str| name.trim_matches(['[', ']']).to_string();
    let variables = ask_for(call, &parts.clone().page_with(name), cx).await?;
    let found = variables
        .into_iter()
        .find(|variable| variable.name == name || bare(&variable.name) == bare(name));
    found.ok_or_else(|| {
        let all = parts.indexed.filter(|all| *all > 0);
        let hint = all.map_or_else(String::new, |all| {
            format!(" It is a list of {all}: name an element by its number.")
        });
        format!(
            "{parent} has no {name}.{hint} Leave the last name out to see what there is; names \
             are matched exactly."
        )
    })
}

/// Asks the debugger for what the tree needs, until it needs nothing.
pub(super) async fn fill(
    call: &Call,
    tree: &mut ValueTree,
    cx: &mut AsyncWindowContext,
) -> Result<(), String> {
    while let Some(parts) = tree.next() {
        match ask_for(call, &parts, cx).await {
            Ok(variables) => tree.take(&parts, variables),
            Err(error) if error == MOVED => return Err(error),
            Err(error) => tree.line(&format!("{} can't be read: {error}", parts.name)),
        }
    }
    Ok(())
}

async fn ask_for(
    call: &Call,
    parts: &ValueParts,
    cx: &mut AsyncWindowContext,
) -> Result<Vec<Variable>, String> {
    match ask(call, parts.command(), cx).await? {
        DebugEvent::Variables { variables, .. } => variables,
        _ => Err(MOVED.into()),
    }
}

async fn ask(
    call: &Call,
    command: DebugCommand,
    cx: &mut AsyncWindowContext,
) -> Result<DebugEvent, String> {
    let answer = read_session(call, cx, |session| session.inspect(command))?;
    answer.await.map_err(|_| MOVED.into())
}

/// The program still stands at the call that was read or approved.
pub(super) fn check_place(
    call: &Call,
    number: u64,
    frame: FrameId,
    cx: &mut AsyncWindowContext,
) -> Result<(), String> {
    read_session(call, cx, |session| {
        let there = session.number() == number && session.call_to_read(Some(frame.0)).is_ok();
        there.then_some(()).ok_or_else(|| MOVED.into())
    })
}

/// How many levels of a value to open.
pub(super) fn depth(call: &Call) -> usize {
    let asked = call.input["depth"].as_u64().unwrap_or(1) as usize;
    asked.clamp(1, MAX_VALUE_DEPTH)
}
