//! The parameters of All Agents: the default one, and what all of them share.

use gpui::{Entity, WeakEntity};
use serde_json::json;

use crate::agents::AgentStore;
use crate::base::icons::agent_icon_name;
use crate::base::params::{Choice, Control, Param};
use crate::base::settings::{self, AgentsSettings, SubagentWorktree, TypingSpeed};
use crate::frame::ui::settings_view::AgentFacts;
use crate::i18n::{tr, trf};

/// The id of the default agent's parameter.
pub(in crate::frame::ui::settings_view) const DEFAULT_AGENT: &str = "agents.default";

/// The default agent among those that are on; none is on — there is nothing to choose from. `first` — the
/// one it is out of the box.
pub(in crate::frame::ui::settings_view) fn default_param(
    agents: &[AgentFacts],
    first: &str,
    store: WeakEntity<AgentStore>,
) -> Option<Param> {
    let on: Vec<&AgentFacts> = agents.iter().filter(|facts| facts.config.enabled).collect();
    let main = on.iter().find(|facts| facts.main).or(on.first())?;
    let choices = on.iter().map(|facts| {
        let agent = facts.agent();
        Choice::new(facts.id(), agent.name.clone()).icon(agent_icon_name(&agent.icon))
    });
    Some(
        Param::new(
            DEFAULT_AGENT,
            tr("Default agent"),
            Control::Segments(choices.collect()),
            main.id(),
            first,
            move |value, _, cx| {
                let Some(id) = value.as_str().map(str::to_string) else {
                    return;
                };
                settings::update_agents(cx, |agents| agents.default = Some(id));
                store
                    .update(cx, |store, cx| store.refresh_default_factory(cx))
                    .ok();
            },
        )
        .heading(tr("Connected Agents"))
        .hint(trf(
            "On buttons: “Explain with {0}”, “Reply with {0}”",
            &[&main.agent().name],
        ))
        .words(tr("main primary provider")),
    )
}

/// The switches all agents share, and how an answer shows.
pub(in crate::frame::ui::settings_view) fn shared_params(
    agents: &AgentsSettings,
    store: &Entity<AgentStore>,
) -> Vec<Param> {
    let mut params = switches(agents, store);
    params.push(worktree(agents));
    params.extend(answer(agents));
    params
}

fn switches(agents: &AgentsSettings, store: &Entity<AgentStore>) -> Vec<Param> {
    let was = AgentsSettings::default();
    let switch = |key: &str,
                  label: &'static str,
                  hint: &'static str,
                  words: &'static str,
                  (on, default): (bool, bool),
                  change: fn(&mut AgentsSettings, bool)| {
        let store = store.downgrade();
        Param::switch(
            format!("agents.{key}"),
            label,
            on,
            default,
            move |on, _, cx| {
                settings::update_agents(cx, |agents| change(agents, on));
                store.update(cx, |_, cx| cx.notify()).ok();
            },
        )
        .heading(tr("Shared for All Agents"))
        .hint(hint)
        .words(words)
    };
    vec![
        switch(
            "diff_tabs",
            tr("Open edits in a diff tab"),
            tr("Show proposed changes side-by-side with the source before accepting"),
            "diff",
            (agents.diff_tabs, was.diff_tabs),
            |agents, on| agents.diff_tabs = on,
        ),
        switch(
            "flux_tools",
            tr("Flux and plugin tools (MCP)"),
            tr("Give agents LSP diagnostics, navigation, open files, and plugin tools"),
            "mcp lsp",
            (agents.flux_tools, was.flux_tools),
            |agents, on| agents.flux_tools = on,
        ),
        switch(
            "flux_instructions",
            tr("Explain Flux tools to agents"),
            tr("In new chats, tell agents how to delegate tasks and receive replies automatically"),
            "mcp",
            (agents.flux_instructions, was.flux_instructions),
            |agents, on| agents.flux_instructions = on,
        ),
        switch(
            "share_selection",
            tr("Attach editor selection"),
            tr("Automatically add the selected code as a chip on new messages"),
            tr("context mention"),
            (agents.share_selection, was.share_selection),
            |agents, on| agents.share_selection = on,
        ),
        switch(
            "restore_sessions",
            tr("Restore open project sessions"),
            tr("Restore chat tabs without starting processes until your first message"),
            tr("chats startup"),
            (agents.restore_sessions, was.restore_sessions),
            |agents, on| agents.restore_sessions = on,
        ),
        switch(
            "shell_commands",
            tr("Shell commands via !"),
            tr("Run commands in the project root and pass output to the agent"),
            tr("terminal exclamation mark"),
            (agents.shell_commands, was.shell_commands),
            |agents, on| agents.shell_commands = on,
        ),
        switch(
            "system_notifications",
            tr("System notifications"),
            tr("Notify when an agent finishes a turn or waits for an answer in the background"),
            "macos windows",
            (agents.system_notifications, was.system_notifications),
            |agents, on| agents.system_notifications = on,
        ),
    ]
}

/// What happens to the worktree of a subagent, whichever agent made it.
fn worktree(agents: &AgentsSettings) -> Param {
    let choices = [
        (SubagentWorktree::Ask, "ask", tr("Ask")),
        (SubagentWorktree::Keep, "keep", tr("Always keep")),
        (SubagentWorktree::Delete, "delete", tr("Always delete")),
    ];
    let key = |way: SubagentWorktree| {
        let known = choices.iter().find(|(known, ..)| *known == way);
        known.map_or("ask", |(_, key, _)| key)
    };
    Param::new(
        "agents.subagent_worktree",
        tr("Worktree after a subagent finishes"),
        Control::Segments(
            choices
                .map(|(_, key, label)| Choice::new(key, label))
                .to_vec(),
        ),
        key(agents.subagent_worktree),
        key(AgentsSettings::default().subagent_worktree),
        move |value, _, cx| {
            let way = choices.iter().find(|(_, key, _)| value == key);
            if let Some((way, ..)) = way {
                settings::update_agents(cx, |agents| agents.subagent_worktree = *way);
            }
        },
    )
    .heading(tr("Shared for All Agents"))
    .words(tr("branch working copy"))
}

/// Whether an answer types itself out, and how fast.
fn answer(agents: &AgentsSettings) -> [Param; 2] {
    let was = AgentsSettings::default();
    let speed = |speed: TypingSpeed| json!(f64::from(speed.factor()));
    let typing = Param::switch(
        "agents.typing",
        tr("Type the answer out"),
        agents.typing,
        was.typing,
        |on, _, cx| settings::update_agents(cx, |agents| agents.typing = on),
    )
    .hint(tr(
        "The text appears letter by letter. Off, it shows as it arrives.",
    ))
    .words(tr("animation speed smooth"));
    let speeds = TypingSpeed::ALL.map(|step| Choice::new(speed(step), step.label()));
    let typing_speed = Param::new(
        "agents.typing_speed",
        tr("Typing speed"),
        Control::Segments(speeds.to_vec()),
        speed(agents.typing_speed),
        speed(was.typing_speed),
        move |value, _, cx| {
            let chosen = TypingSpeed::ALL
                .into_iter()
                .find(|step| crate::base::params::same(value, &speed(*step)));
            if let Some(chosen) = chosen {
                settings::update_agents(cx, |agents| agents.typing_speed = chosen);
            }
        },
    )
    .hint(tr("It can also be changed under an answer that is typing."))
    .words(tr("pace fast slow"))
    .enabled(agents.typing);
    [typing, typing_speed].map(|param| param.heading(tr("Answers")))
}

#[cfg(test)]
mod tests {
    use gpui::WeakEntity;

    use super::*;
    use crate::agents::CliState;
    use crate::frame::ui::settings_view::implementations::agent_facts::tests::{factories, facts};

    fn all() -> Vec<AgentFacts> {
        factories()
            .map(|factory| facts(factory, CliState::Missing))
            .to_vec()
    }

    fn told(agents: &[AgentFacts]) -> Option<(String, Vec<String>)> {
        let param = default_param(agents, "claude", WeakEntity::new_invalid())?;
        let choices = param.control.choices().iter();
        let ids = choices.filter_map(|choice| choice.value.as_str().map(str::to_string));
        Some((param.value.as_str()?.to_string(), ids.collect()))
    }

    #[test]
    fn the_default_agent_is_one_of_those_that_are_on() {
        let mut agents = all();
        agents[1].main = true;
        let ids = ["claude", "chatgpt", "gemini"].map(str::to_string).to_vec();
        assert_eq!(told(&agents), Some(("chatgpt".to_string(), ids)));
        agents[0].config.enabled = false;
        let on = ["chatgpt", "gemini"].map(str::to_string).to_vec();
        assert_eq!(told(&agents), Some(("chatgpt".to_string(), on)));
        for facts in &mut agents {
            facts.config.enabled = false;
        }
        assert_eq!(told(&agents), None);
    }

    #[test]
    fn nothing_shared_is_changed_out_of_the_box() {
        let agents = AgentsSettings::default();
        assert!(!worktree(&agents).changed());
        assert!(answer(&agents).iter().all(|param| !param.changed()));
        let silent = AgentsSettings {
            typing: false,
            typing_speed: TypingSpeed::Double,
            ..AgentsSettings::default()
        };
        let [typing, speed] = answer(&silent);
        assert!(typing.changed() && speed.changed());
        assert!(!speed.enabled, "the speed of nothing");
    }
}
