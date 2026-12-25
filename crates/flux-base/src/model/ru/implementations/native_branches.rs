//! Release 0.10.0: the branches popup (part 1F).

pub(super) const STRINGS: &[(&str, &str)] = &[
    ("Create Repository", "Создать репозиторий"),
    ("Repository not created", "Репозиторий не создан"),
    (
        "Git keeps the history of the project in it.",
        "В нём Git хранит историю проекта.",
    ),
    (
        "No branches before the first commit",
        "До первого коммита веток нет",
    ),
    (
        "No remote repository to fetch from",
        "Нет удалённого репозитория для Fetch",
    ),
    (
        "Checking out '{0}' would overwrite local changes",
        "Переход на «{0}» перезапишет локальные изменения",
    ),
    (
        "They can be stashed and brought back after the checkout, or thrown away.",
        "Их можно убрать в stash и вернуть после перехода или отбросить.",
    ),
];

pub(super) const PLURALS: &[(&str, [&str; 3])] = &[];
