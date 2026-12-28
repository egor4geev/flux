//! Bot part 1: API 0.6 for plugins — `claude-remote`, tasks, the install question's warnings (agent B).

pub(super) const STRINGS: &[(&str, &str)] = &[
    (
        "Send this photo to Flux Remote?",
        "Отправить фото в Flux Remote?",
    ),
    ("Board snapshot · {0}", "Снимок доски · {0}"),
    ("Photo · {0}", "Фото · {0}"),
    // The install question (plugins/manager.rs).
    (
        "Read and write in every Claude session and answer Claude's requests for you",
        "Читать и писать во все сессии Claude и отвечать на его запросы за вас",
    ),
    (
        "Read your tasks from other plugins and run their actions",
        "Читать ваши задачи из других плагинов и запускать их действия",
    ),
    (
        "Give your tasks to other plugins that ask, and run its actions on them",
        "Отдавать ваши задачи другим плагинам по запросу и выполнять для них свои действия",
    ),
    (
        "Add to the sessions in the Claude console: {0}",
        "Добавлять к сессиям в пульте Claude: {0}",
    ),
];

pub(super) const PLURALS: &[(&str, [&str; 3])] = &[];
