//! Release 0.10.0: the message field (part 2D).

pub(super) const STRINGS: &[(&str, &str)] = &[
    // What the empty field says while the agent waits.
    (
        "Answer {0} above, or say what to do instead",
        "Ответьте {0} выше или напишите, что сделать вместо этого",
    ),
    (
        "Approve the plan above, or say what to change",
        "Одобрите план выше или напишите, что изменить",
    ),
    (
        "Choose an answer above, or write your own",
        "Выберите ответ выше или напишите свой",
    ),
    // The same in a narrow column.
    ("Or say what to do instead", "Или что сделать вместо этого"),
    ("Or say what to change", "Или что изменить в плане"),
    ("Or write your own answer", "Или свой ответ"),
    ("Your message will wait", "Сообщение подождёт"),
    ("Write to {0}…", "Напишите {0}…"),
    // Writing the answer.
    ("Answer", "Ответить"),
    ("Your answer · {0}", "Свой ответ · {0}"),
    (
        "What to change in the plan of {0}?",
        "Что изменить в плане {0}?",
    ),
    // The model and the effort.
    ("Model and effort", "Модель и усилие"),
    ("Model · listed by {0}", "Модель · список от {0}"),
    ("by default", "по умолчанию"),
    ("{0} Settings…", "Настройки {0}…"),
    // The permission modes.
    ("Permissions · {0}", "Разрешения · {0}"),
    (
        "Confirm edits and commands by the agent's rules.",
        "Подтверждать правки и команды по правилам агента.",
    ),
    (
        "Allow file edits in the project.",
        "Разрешать правки файлов в проекте.",
    ),
    (
        "Explore the project without editing it.",
        "Изучать проект без правок.",
    ),
    (
        "Decline whatever isn't allowed in advance.",
        "Отклонять действия, не разрешённые заранее.",
    ),
    (
        "Let the agent judge which actions are safe.",
        "Доверить агенту оценку безопасных действий.",
    ),
    (
        "Edits and commands without asking.",
        "Правки и команды без запроса подтверждения.",
    ),
    (
        "The mode applies to this chat only.",
        "Режим действует только в этом чате.",
    ),
    ("Turn on “{0}”?", "Включить «{0}»?"),
    (
        "{0} will edit files and run commands without asking.",
        "{0} будет править файлы и запускать команды, ничего не спрашивая.",
    ),
    ("Don't turn on", "Не включать"),
    // What goes along with a message.
    ("Add to the message", "Добавить к сообщению"),
    ("Attach pictures or files…", "Приложить картинки или файлы…"),
    ("Editor selection", "Выделение редактора"),
    ("A file of the project…", "Файл проекта…"),
    (
        "PNG, JPEG, GIF, WebP up to 10 MB; other files go as mentions.",
        "PNG, JPEG, GIF, WebP до 10 МБ; остальные файлы уйдут упоминанием.",
    ),
    (
        "Preview local prompt enhancement",
        "Предпросмотр локального улучшения запроса",
    ),
    ("Prompt to enhance", "Запрос для улучшения"),
    ("Enter a prompt after /enhance", "Введите запрос после /enhance"),
    (
        "Local enhancement unavailable; original prompt preserved",
        "Локальное улучшение недоступно; исходный запрос сохранён",
    ),
    // The lists of @ and /.
    ("insert", "вставить"),
    ("No such file in the project", "Такого файла в проекте нет"),
    ("No such command", "Такой команды нет"),
    // The messages that wait for the turn to end.
    ("Change", "Изменить"),
];

pub(super) const PLURALS: &[(&str, [&str; 3])] = &[];
