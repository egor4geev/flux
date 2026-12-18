//! Stage 9: Claude Code — questions to the user: permissions, edits, the plan, Claude's questions,
//! the task list, the proposed edit's diff tab (`claude_cards.rs`, `claude_diff.rs`).

pub(super) const STRINGS: &[(&str, &str)] = &[
    ("Allow", "Разрешить"),
    ("Deny", "Отклонить"),
    ("Deny…", "Отклонить…"),
    ("Reject", "Отклонить"),
    ("Reject…", "Отклонить…"),
    ("Approve", "Одобрить"),
    ("Approve, and accept edits", "Одобрить и принимать правки"),
    ("Keep Planning", "Планировать дальше"),
    ("Keep Planning…", "Планировать дальше…"),
    (
        "Accept all edits in this session",
        "Принимать все правки в этой сессии",
    ),
    (
        "Allow, and accept edits in this session",
        "Разрешить и принимать правки в этой сессии",
    ),
    (
        "Allow, and stop asking in this session",
        "Разрешить и больше не спрашивать в этой сессии",
    ),
    (
        "Allow, and switch to plan mode",
        "Разрешить и перейти в режим плана",
    ),
    (
        "Allow, and don't ask again for {0} {1}",
        "Разрешить и больше не спрашивать: {0} {1}",
    ),
    (
        "Accept, and don't ask again for {0} {1}",
        "Принять и больше не спрашивать: {0} {1}",
    ),
    (
        "Allow, and allow access to {0} {1}",
        "Разрешить и открыть доступ к {0} {1}",
    ),
    ("in this session", "в этой сессии"),
    ("in this project", "в этом проекте"),
    ("in this project, for everyone", "в этом проекте для всех"),
    ("in all projects", "во всех проектах"),
    ("fetches from {0}", "загрузки с {0}"),
    ("web pages", "веб-страницы"),
    ("web searches", "поиск в интернете"),
    ("reading {0}", "чтение {0}"),
    ("edits of {0}", "правки {0}"),
    ("Run a command?", "Выполнить команду?"),
    ("Fetch a web page?", "Загрузить веб-страницу?"),
    ("Search the web?", "Искать в интернете?"),
    ("Read outside the project?", "Читать вне проекта?"),
    ("Edit a notebook?", "Изменить блокнот?"),
    ("Start a subagent?", "Запустить субагента?"),
    ("Use {0}?", "Использовать {0}?"),
    ("Path: {0}", "Путь: {0}"),
    ("the project folder", "папке проекта"),
    ("Subagent", "Субагент"),
    ("Create {0}", "Создать {0}"),
    ("Edit {0}", "Изменить {0}"),
    ("Overwrite {0}", "Перезаписать {0}"),
    ("Open Diff", "Открыть дифф"),
    ("… {0} more changed lines", "… ещё изменённых строк: {0}"),
    ("The edit doesn't apply: {0}", "Правка не применяется: {0}"),
    ("The file doesn't exist", "Файла нет"),
    (
        "The edit has no text to replace",
        "В правке нет заменяемого текста",
    ),
    (
        "The text to replace isn't in the file any more",
        "Заменяемого текста в файле больше нет",
    ),
    (
        "The text to replace occurs more than once",
        "Заменяемый текст встречается больше одного раза",
    ),
    ("Claude's plan", "План Claude"),
    ("What should change in the plan?", "Что изменить в плане?"),
    (
        "Tell Claude what to do instead (optional)",
        "Скажите Claude, что делать вместо этого (необязательно)",
    ),
    ("Claude asks", "Claude спрашивает"),
    ("{0} questions", "Вопросов: {0}"),
    ("Several answers", "Несколько ответов"),
    ("Other…", "Другое…"),
    ("Your answer", "Ваш ответ"),
    ("Back", "Назад"),
    ("Next", "Далее"),
    ("Submit", "Отправить"),
    ("Tasks", "Задачи"),
    ("In the background", "В фоне"),
    // Part 10.5: the tooltips of the rows of "In the background" (a click shows the task).
    ("Watch the agent", "Смотреть, что делает агент"),
    ("Show the command", "Показать команду"),
    ("Stop", "Остановить"),
    // The proposal tab (`editor/diff_view.rs`); who proposes — "{0} proposes changes to {1}" and
    // "Proposed by {0}" in `plugins/review.rs`.
    (
        "Edit the right side or reject changes with the arrows",
        "Правьте справа или отклоняйте изменения стрелками",
    ),
    (
        "Accept applies your version of the right side",
        "«Принять» применит вашу версию правой стороны",
    ),
    ("Current version", "Текущая версия"),
    ("Reject This Change", "Отклонить это изменение"),
];

pub(super) const PLURALS: &[(&str, [&str; 3])] = &[];
