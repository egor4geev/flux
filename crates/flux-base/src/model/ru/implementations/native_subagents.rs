//! Release 0.10.0: subagents, the search in a chat, the states of the agents (part 2F).

pub(super) const STRINGS: &[(&str, &str)] = &[
    // The top of a subagent's conversation.
    (
        "The agent works — {0} waits for its answer",
        "Агент работает — {0} ждёт его итог",
    ),
    (
        "The agent is done — its answer went to {0}",
        "Агент закончил — итог передан {0}",
    ),
    ("Stop the agent “{0}”?", "Остановить агента «{0}»?"),
    (
        "{0} gets what the agent has done so far.",
        "{0} получит то, что агент успел сделать.",
    ),
    ("The subagent didn't start", "Субагент не запустился"),
];

pub(super) const PLURALS: &[(&str, [&str; 3])] = &[];
