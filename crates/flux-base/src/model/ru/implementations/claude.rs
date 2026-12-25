//! Stage 9: Claude Code — the hub, the Claude window, sign-in, the status bar, notifications,
//! settings (`agents/store.rs`, `claude_panel.rs`, `agents/session.rs`).

pub(super) const STRINGS: &[(&str, &str)] = &[
    ("Claude", "Claude"),
    ("Claude Code", "Claude Code"),
    ("New Session", "Новая сессия"),
    // Statuses of a session.
    ("Ready", "Готов"),
    ("Working…", "Работает…"),
    ("Waiting for you", "Ждёт вас"),
    ("Stopped", "Остановлен"),
    // The Claude window: its menus and what it says before a session.
    ("More", "Ещё"),
    ("All Sessions", "Все сессии"),
    ("Open in Terminal", "Открыть в терминале"),
    ("Close Session", "Закрыть сессию"),
    ("Claude Code Settings…", "Настройки Claude Code…"),
    ("Looking for Claude Code…", "Ищем Claude Code…"),
    ("Claude Code isn't installed", "Claude Code не установлен"),
    (
        "Flux runs the Claude Code CLI with your Claude subscription. Install it, then sign in.",
        "Flux запускает Claude Code CLI с вашей подпиской Claude. Установите его, затем войдите.",
    ),
    ("Native installer", "Официальный установщик"),
    ("Homebrew", "Homebrew"),
    ("npm", "npm"),
    (
        "Claude Code needs Git for Windows",
        "Для Claude Code нужен Git for Windows",
    ),
    (
        "On Windows, Claude Code runs its commands in Git Bash, which comes with Git for Windows. Install it from git-scm.com, then check again.",
        "В Windows Claude Code выполняет команды в Git Bash, который ставится вместе с Git for Windows. Установите его с git-scm.com и проверьте снова.",
    ),
    ("Type in Terminal", "Вписать в терминал"),
    ("Check Again", "Проверить снова"),
    ("Set Path…", "Указать путь…"),
    ("Sign in to Claude", "Войдите в Claude"),
    (
        "Claude Code works with your Claude account: a Pro, Max, Team or Enterprise subscription. Signing in opens the browser.",
        "Claude Code работает с вашим аккаунтом Claude — подпиской Pro, Max, Team или Enterprise. Вход откроет браузер.",
    ),
    ("Sign In", "Войти"),
    ("Claude Code doesn't respond", "Claude Code не отвечает"),
    ("Start a session", "Начните сессию"),
    (
        "Claude works in {0}: ask it to explain, fix or build something.",
        "Claude работает в {0}: попросите его объяснить, исправить или сделать что-нибудь.",
    ),
    (
        "Ask Claude to explain, fix or build something.",
        "Попросите Claude объяснить, исправить или сделать что-нибудь.",
    ),
    ("Open Claude from anywhere", "Открыть Claude откуда угодно"),
    (
        "Mention the selection in the message",
        "Упомянуть выделение в сообщении",
    ),
    ("Signed in as {0}", "Вход выполнен: {0}"),
    // Notifications.
    ("Claude needs your permission", "Claude просит разрешения"),
    ("Claude asks a question", "Claude задаёт вопрос"),
    ("Claude's plan is ready", "План Claude готов"),
    ("Show", "Показать"),
    ("Claude finished: {0}", "Claude закончил: {0}"),
    (
        "Claude stopped with an error: {0}",
        "Claude остановился с ошибкой: {0}",
    ),
    ("Claude stopped: {0}", "Claude остановлен: {0}"),
    (
        "The process exited with code {0}.",
        "Процесс завершился с кодом {0}.",
    ),
    (
        "The process ended unexpectedly.",
        "Процесс неожиданно завершился.",
    ),
    // Closing a session, the window.
    ("Stop “{0}”?", "Остановить «{0}»?"),
    (
        "Claude is working in this session. Closing the session stops Claude. Its changes stay.",
        "Claude работает в этой сессии. Закрытие сессии остановит Claude. Сделанные изменения останутся.",
    ),
    ("Stop and Close", "Остановить и закрыть"),
    ("Stop", "Остановить"),
    // Rename.
    ("Rename Session", "Переименовать сессию"),
    ("Session name", "Название сессии"),
    ("Enter a name", "Введите название"),
    // The status bar: the subscription's limits.
    ("5-hour limit", "Лимит на 5 часов"),
    ("Weekly limit", "Недельный лимит"),
    ("{0}: {1}%, resets {2}", "{0}: {1}%, сброс {2}"),
    ("in {0} min", "через {0} мин"),
    ("in {0} h", "через {0} ч"),
    ("in {0} h {1} min", "через {0} ч {1} мин"),
    ("in {0} days", "через {0} дн."),
    // Settings → Claude Code.
    (
        "Claude Code in Flux: chats in editor tabs, the console on the left ({0}). Flux runs your claude command line tool, signed in with your Claude subscription.",
        "Claude Code во Flux: чаты во вкладках редактора, пульт слева ({0}). Flux запускает вашу утилиту claude со входом по подписке Claude.",
    ),
    ("Enable Claude Code", "Включить Claude Code"),
    (
        "The Claude console in the launchpad, {0} and {1}.",
        "Пульт Claude в лаунчпаде, {0} и {1}.",
    ),
    ("Command Line Tool", "Консольная утилита"),
    ("Executable", "Исполняемый файл"),
    ("Looking…", "Ищем…"),
    ("Not found", "Не найден"),
    ("found", "найден"),
    ("Choose…", "Выбрать…"),
    ("Choose", "Выбрать"),
    ("Account", "Аккаунт"),
    ("Signed in", "Вход выполнен"),
    ("Signed out", "Вход не выполнен"),
    ("New Sessions", "Новые сессии"),
    ("Model", "Модель"),
    ("Default", "По умолчанию"),
    ("Default: {0}", "По умолчанию: {0}"),
    ("Effort", "Усилие"),
    ("Low", "Низкое"),
    ("Medium", "Среднее"),
    ("High", "Высокое"),
    ("Max", "Максимальное"),
    ("Ask Before Edits", "Спрашивать перед правками"),
    ("Accept Edits", "Принимать правки"),
    ("Plan", "План"),
    ("Auto", "Авто"),
    ("Bypass Permissions", "Без разрешений"),
    (
        "A session can change them in the chat; these are what a new one starts with.",
        "Сессия может поменять их в чате; здесь — то, с чем начинается новая.",
    ),
    ("Chat", "Чат"),
    (
        "Show proposed edits in a diff tab",
        "Показывать предложенные правки во вкладке диффа",
    ),
    (
        "An edit Claude asks about also opens next to your tabs, where hunks can be taken one by one.",
        "Правка, о которой спрашивает Claude, открывается и рядом с вашими вкладками — там куски можно принимать по одному.",
    ),
    (
        "Share the editor's selection",
        "Делиться выделением редактора",
    ),
    (
        "The file and the selected lines go along with a message as a mention.",
        "Файл и выделенные строки уходят вместе с сообщением как упоминание.",
    ),
    (
        "Show subscription limits in the status bar",
        "Показывать лимиты подписки в строке состояния",
    ),
    (
        "How much of the 5-hour and the weekly limits is used.",
        "Сколько израсходовано из 5-часового и недельного лимитов.",
    ),
    (
        "Reopen sessions with the project",
        "Открывать сессии вместе с проектом",
    ),
    (
        "The sessions open when the project closed come back, their history read from Claude Code's transcripts.",
        "Сессии, открытые при закрытии проекта, возвращаются, а их история читается из записей Claude Code.",
    ),
    // Part 10.2
    (
        "Claude answers the output of ! commands",
        "Claude отвечает на вывод команд !",
    ),
    (
        "A command typed after ! runs in the project's root; its output goes to Claude. On — Claude answers it at once; off — it sees the output with your next message. {0} runs a command the other way.",
        "Команда после ! выполняется в корне проекта, её вывод получает Claude. Включено — Claude сразу отвечает на него; выключено — увидит вывод вместе с вашим следующим сообщением. {0} запускает команду наоборот.",
    ),
    (
        "Notify when a session finishes or waits",
        "Уведомлять, когда сессия закончила или ждёт",
    ),
    (
        "A macOS notification while Flux isn't the active app.",
        "Уведомление macOS, пока Flux не активное приложение.",
    ),
    (
        "A Windows notification while Flux isn't the active app.",
        "Уведомление Windows, пока Flux не активное приложение.",
    ),
    ("Flux Tools for Claude", "Инструменты Flux для Claude"),
    (
        "Give Claude the tools of Flux",
        "Дать Claude инструменты Flux",
    ),
    (
        "Problems the language servers find, definitions, usages and symbols, the open files. Takes effect in new sessions.",
        "Проблемы, найденные языковыми серверами, определения, использования и символы, открытые файлы. Действует в новых сессиях.",
    ),
    (
        "Tell Claude about new problems after its edits",
        "Сообщать Claude о новых проблемах после его правок",
    ),
    (
        "After an edit, the errors the language server finds in the file go back to Claude, so it fixes them at once.",
        "После правки ошибки, которые языковой сервер находит в файле, уходят Claude — и он сразу их исправляет.",
    ),
    ("Additional Arguments", "Дополнительные аргументы"),
    (
        "Given to claude when a session starts, after the ones Flux uses: --add-dir, --mcp-config, --settings…",
        "Передаются claude при запуске сессии, после аргументов Flux: --add-dir, --mcp-config, --settings…",
    ),
    // The command palette (action names).
    ("Toggle Claude", "Показать или скрыть Claude"),
    ("Add Selection To Claude", "Добавить выделение в Claude"),
    ("Interrupt", "Прервать"),
    ("Open In Terminal", "Открыть в терминале"),
    ("Open Settings", "Открыть настройки"),
    (
        "Editing messages isn't supported by this agent",
        "Этот агент не поддерживает правку сообщений",
    ),
];

pub(super) const PLURALS: &[(&str, [&str; 3])] = &[];
