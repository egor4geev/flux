//! Russian strings for the multi-agent UI (Part 3 — Agents console, draft switcher, Settings,
//! Welcome slide, region popover, dynamic `{agent}` labels, and agent schema fields).

pub(super) const STRINGS: &[(&str, &str)] = &[
    (
        "Allow {0} to edit files?",
        "Разрешить агенту {0} изменять файлы?",
    ),
    (
        "Start the subagent in a separate Git worktree.",
        "Запустить субагента в отдельном рабочем дереве Git.",
    ),
    (
        "Start the subagent in the current project.",
        "Запустить субагента в текущем проекте.",
    ),
    ("Subagent launch cancelled", "Запуск субагента отменён"),
    (
        "Could not create worktree. {0}",
        "Не удалось создать worktree. {0}",
    ),
    (
        "Keep the worktree for “{0}”?",
        "Оставить worktree для «{0}»?",
    ),
    (
        "Deleting the worktree also deletes its branch and uncommitted changes.",
        "Вместе с worktree удалятся его ветка и незакоммиченные изменения.",
    ),
    ("Delete worktree", "Удалить worktree"),
    ("Keep worktree", "Оставить worktree"),
    (
        "Subagent worktree closed",
        "Рабочее дерево субагента закрыто",
    ),
    ("Could not delete worktree", "Не удалось удалить worktree"),
    // --- General & Launchpad ---
    ("Agents", "Агенты"),
    ("All agents", "Все агенты"),
    ("Call chain", "Цепочка вызовов"),
    ("Image generation", "Генерация изображения"),
    ("Generation prompt", "Промпт генерации"),
    ("Image unavailable", "Изображение недоступно"),
    ("Open in System App", "Открыть в системном приложении"),
    ("Save a copy…", "Сохранить копию…"),
    ("Open Agents", "Открыть окно агентов"),
    ("Agents Settings…", "Настройки агентов…"),
    ("Connect an agent…", "Подключить агента…"),
    ("the agent", "агент"),
    ("agent", "агент"),
    ("Before agent", "До агента"),
    ("New session", "Новая сессия"),
    ("Open chat", "Открыть чат"),
    ("Configure", "Настроить"),
    ("5h", "5ч"),
    ("7d", "7д"),
    // --- Agents console & onboarding ---
    ("Choose Agent…", "Выбрать агента…"),
    ("Looking for coding agents…", "Ищем агентов для кода…"),
    ("No agents connected", "Агенты не подключены"),
    (
        "Connect Claude Code, Google Gemini or ChatGPT in Agents Settings, or install an agent and check again.",
        "Подключите Claude Code, Google Gemini или ChatGPT в настройках агентов либо установите агента и проверьте снова.",
    ),
    ("Always for {0}", "Всегда для {0}"),
    // ChatGPT's choices that last (`flux-codex`): the Agents console's and the bot's buttons.
    ("Always allow this command", "Всегда разрешать эту команду"),
    ("Allow for session", "Разрешать до конца сессии"),
    ("{0} (default)", "{0} (основной)"),
    ("{0} (turned off)", "{0} (выключен)"),
    ("Sign in to {0}", "Войдите в {0}"),
    (
        "{0} is installed, but sign-in is required. Signing in opens the browser.",
        "{0} установлен, но нужен вход. Вход откроется в браузере.",
    ),
    ("5 h: {0}% ({1})", "5 ч: {0}% ({1})"),
    ("7 days: {0}% ({1})", "7 дней: {0}% ({1})"),
    ("{0} doesn't respond", "{0} не отвечает"),
    // --- Agent notifications & status ---
    ("{0} needs your permission", "{0} ждёт разрешения"),
    ("{0} asks a question", "{0} задаёт вопрос"),
    ("{0}'s plan is ready", "План {0} готов"),
    ("{0} wants to edit a file", "{0} хочет изменить файл"),
    ("{0} wants to run a command", "{0} хочет выполнить команду"),
    ("{0} asks permission: {1}", "{0} просит разрешение: {1}"),
    ("{0} finished: {1}", "{0} закончил: {1}"),
    ("{0} stopped: {1}", "{0} остановился: {1}"),
    (
        "{0} stopped with an error: {1}",
        "{0} остановился с ошибкой: {1}",
    ),
    ("Context {0}%", "Контекст {0}%"),
    (
        "{0} is working in this session. Archiving it stops {0}. Its changes stay.",
        "{0} работает в этой сессии. Архивация остановит {0}. Его изменения останутся.",
    ),
    (
        "{0} is working in this session. Closing it stops {0}. Its changes stay.",
        "{0} работает в этой сессии. Закрытие остановит {0}. Его изменения останутся.",
    ),
    // --- Draft & Chat composer / cards / transcript ---
    ("NEW SESSION · DRAFT", "НОВАЯ СЕССИЯ · ЧЕРНОВИК"),
    (
        "Choose an agent before starting",
        "Выберите агента перед стартом",
    ),
    (
        "The process and history entry appear only on your first message — you can switch agents freely here.",
        "Процесс и запись в истории появятся только с первым сообщением — здесь можно свободно переключать агентов.",
    ),
    ("Write to {0} to start", "Напишите {0}, чтобы начать"),
    (
        "The process and history entry appear only on your first message.",
        "Процесс и запись в истории появятся только с первым сообщением.",
    ),
    ("Flux tools", "Инструменты Flux"),
    ("Images & context", "Картинки и контекст"),
    ("Region unknown", "Регион неизвестен"),
    ("Region {0} ✓", "Регион {0} ✓"),
    ("Region {0} — blocked", "Регион {0} — заблокирован"),
    ("Switch Agent", "Сменить агента"),
    ("{0} answers the output", "{0} ответит на вывод"),
    ("{0} only reads the output", "{0} только прочитает вывод"),
    (
        "{0} is blocked by the country check",
        "{0} заблокирован проверкой страны",
    ),
    (
        "The text stays here until {0} is unblocked",
        "Текст останется здесь, пока {0} не разблокируют",
    ),
    (
        "Answer {0} above, or write here",
        "Ответьте {0} выше или напишите здесь",
    ),
    (
        "{0} is working — your message will wait",
        "{0} работает — сообщение подождёт",
    ),
    (
        "{0} stopped — a message resumes the session",
        "{0} остановился — сообщение продолжит сессию",
    ),
    (
        "Write to {0}… (@ — file, / — commands)",
        "Напишите {0}… (@ — файл, / — команды)",
    ),
    (
        "Write to {0}… (@ — file, / — commands, ! — shell command)",
        "Напишите {0}… (@ — файл, / — команды, ! — команда оболочки)",
    ),
    ("Starting {0}…", "Запускаем {0}…"),
    ("Ask {0} about this project", "Спросите {0} об этом проекте"),
    (
        "Ask {0}… @ for files, / for commands",
        "Спросите {0}… @ — файл, / — команды",
    ),
    (
        "Tell {0} what to do instead (optional)",
        "Подскажите {0}, что сделать вместо этого (необязательно)",
    ),
    ("{0}'s plan", "План {0}"),
    ("{0} asks", "{0} спрашивает"),
    ("0 new LSP errors", "0 новых ошибок LSP"),
    ("called flux:{0}", "вызвал flux:{0}"),
    // --- Editor menu, context actions, hover, palette ---
    ("Explain", "Объяснить"),
    ("Fix", "Исправить"),
    ("Find Problems", "Найти проблемы"),
    ("Write Tests", "Написать тесты"),
    ("Add Documentation", "Добавить документацию"),
    ("Send Selection", "Отправить выделение"),
    ("Send File", "Отправить файл"),
    ("Run in {0}…", "Запустить в {0}…"),
    ("Explain with {0}", "Объяснить с {0}"),
    ("Fix with {0}", "Исправить с помощью {0}"),
    ("Find Problems with {0}", "Найти проблемы с помощью {0}"),
    ("Write Tests with {0}", "Написать тесты с помощью {0}"),
    (
        "Add Documentation with {0}",
        "Добавить документацию с помощью {0}",
    ),
    ("Send Selection to {0}", "Отправить выделение в {0}"),
    ("Send to {0}", "Отправить в {0}"),
    (
        "Save the file first: {0} reads it from the disk",
        "Сначала сохраните файл: {0} читает его с диска",
    ),
    // --- Commit panel ---
    ("Write with {0}", "Написать с {0}"),
    ("{0} isn't ready", "{0} не готов"),
    ("{0}'s answer was empty", "Ответ {0} оказался пустым"),
    (
        "{0} couldn't write the commit message",
        "{0} не смог написать сообщение коммита",
    ),
    ("Rollback All {0} Changes…", "Откатить все изменения {0}…"),
    ("Rollback to Before {0}…", "Откатить до изменений {0}…"),
    (
        "Roll back {0}'s changes in “{1}”?",
        "Откатить изменения {0} в «{1}»?",
    ),
    (
        "Roll back {0}'s changes {1}?",
        "Откатить изменения {0} {1}?",
    ),
    (
        "The files get back their text from before {0} changed them.",
        "Файлам вернётся текст, который был до изменений {0}.",
    ),
    (
        "Files {0} created are moved to the Trash.",
        "Файлы, созданные {0}, переместятся в Корзину.",
    ),
    (
        "Files {0} created are moved to the Recycle Bin.",
        "Файлы, созданные {0}, переместятся в Корзину.",
    ),
    (
        "Rolled back {0}'s changes: {1}",
        "Откатили изменения {0}: {1}",
    ),
    (
        "Rolled back {0}'s changes in {1}",
        "Откатили изменения {0} в {1}",
    ),
    (
        "Couldn't roll back {0}'s changes",
        "Не удалось откатить изменения {0}",
    ),
    // --- Region status & popover ---
    (
        "A shared proxy is checked once; an agent's own proxy is checked separately.",
        "Общий прокси проверяется один раз; свой прокси агента — отдельно.",
    ),
    ("blocked", "заблокировано"),
    ("checking…", "проверяем…"),
    ("Check", "Проверить"),
    ("System proxy", "Системный прокси"),
    ("Custom proxy", "Свой прокси"),
    (
        "Not a proxy address: http://host:port or socks5://host:port. The agent keeps its proxy until it's fixed.",
        "Это не адрес прокси: нужен http://хост:порт или socks5://хост:порт. Пока адрес не исправлен, у агента остаётся прежний прокси.",
    ),
    ("Direct", "Напрямую"),
    ("check off", "проверка выключена"),
    ("no countries blocked", "стран в списке нет"),
    ("Unknown · blocked", "Неизвестно · блок"),
    ("Settings → Agents", "Настройки → Агенты"),
    ("{0} of {1} available", "{0} из {1} доступны"),
    ("Proxy: {0}", "Прокси: {0}"),
    ("block: {0}", "блок: {0}"),
    ("{0} · allowed", "{0} · разрешено"),
    ("{0}'s requests are allowed", "Запросы {0} разрешены"),
    ("{0} · blocked", "{0} · заблокировано"),
    ("{0} is available again", "{0} снова доступен"),
    ("{0} is available again · {1}", "{0} снова доступен · {1}"),
    (
        "Nothing goes to {0} until the country is known.",
        "В {0} ничего не уйдёт, пока страна неизвестна.",
    ),
    (
        "Nothing goes to {0} until the country changes.",
        "В {0} ничего не уйдёт, пока страна не сменится.",
    ),
    ("Flux stopped {0}", "Flux остановил {0}"),
    // --- Settings → Agents ---
    (
        "On buttons: “Explain with {0}”, “Reply with {0}”",
        "На кнопках: «Объяснить с {0}», «Ответить с {0}»",
    ),
    (
        "Stops only {0} sessions and processes.",
        "Останавливает только сессии и процессы {0}.",
    ),
    (
        "A custom proxy applies to both the agent process and its country check.",
        "Свой прокси действует и на процесс агента, и на его проверку страны.",
    ),
    (
        "No countries on the list: {0} is blocked only when the country can't be found out.",
        "Список пуст: {0} блокируется, только когда страну не удаётся определить.",
    ),
    ("Default agent", "Основной агент"),
    (
        "No agent enabled — buttons show “Connect an agent…”",
        "Ни один агент не включён — кнопки покажут «Подключить агента…»",
    ),
    ("Connected Agents", "Подключённые агенты"),
    ("Sign in required", "Нужен вход"),
    ("Doesn't respond", "Не отвечает"),
    ("Needs Git for Windows", "Нужен Git for Windows"),
    ("Shared for All Agents", "Общее для всех агентов"),
    (
        "Worktree after a subagent finishes",
        "Worktree после завершения работы субагента",
    ),
    ("Always keep", "Оставлять"),
    ("Always delete", "Удалять"),
    (
        "Open edits in a diff tab",
        "Открывать правки во вкладке диффа",
    ),
    (
        "Show proposed changes side-by-side with the source before accepting",
        "Показывать предложенные правки рядом с исходником до подтверждения",
    ),
    (
        "Flux and plugin tools (MCP)",
        "Инструменты Flux и плагинов (MCP)",
    ),
    (
        "Give agents LSP diagnostics, navigation, open files, and plugin tools",
        "Передавать агентам диагностику LSP, навигацию, открытые файлы и инструменты плагинов",
    ),
    (
        "Attach editor selection",
        "Передавать выделение из редактора",
    ),
    (
        "Automatically add the selected code as a chip on new messages",
        "Автоматически добавлять выделенный код чипом к новым сообщениям",
    ),
    (
        "Restore open project sessions",
        "Восстанавливать открытые сессии проекта",
    ),
    (
        "Restore chat tabs without starting processes until your first message",
        "Возвращать вкладки чатов без запуска процессов до первого сообщения",
    ),
    ("Shell commands via !", "Команды оболочки через !"),
    (
        "Run commands in the project root and pass output to the agent",
        "Запускать команды в корне проекта и передавать вывод агенту",
    ),
    ("System notifications", "Системные уведомления"),
    (
        "Notify when an agent finishes a turn or waits for an answer in the background",
        "Сообщать, когда агент закончил ход или ждёт ответа в фоне",
    ),
    (
        "Connected agents and shared rules. The default agent's name appears on editor and plugin buttons.",
        "Подключённые агенты и общие правила. Имя основного агента показывается на кнопках в редакторе и плагинах.",
    ),
    ("Agent not found", "Агент не найден"),
    ("Make Default", "Сделать основным"),
    ("In Terminal", "В терминале"),
    ("Empty — search PATH", "Пусто — искать в PATH"),
    (
        "New Sessions · Lists from Agent",
        "Новые сессии · списки от агента",
    ),
    (
        "Proxy for check and launch",
        "Прокси для проверки и запуска",
    ),
    ("Additional arguments", "Дополнительные аргументы"),
    (
        "Edits with diff, review & rollback",
        "Правки с диффом, обзором и откатом",
    ),
    (
        "Multiple-choice questions & plan",
        "Вопросы с вариантами и план",
    ),
    ("Flux and plugin tools", "Инструменты Flux и плагинов"),
    ("Session history & resume", "История сессий и продолжение"),
    ("Images & context usage", "Картинки и расход контекста"),
    (
        "Subscription limits (5 h & weekly)",
        "Лимиты подписки (5 ч и неделя)",
    ),
    (
        "Edit proposed diff before accepting",
        "Правка диффа до принятия",
    ),
    ("Live subagent progress", "Живой прогресс субагентов"),
    ("Account: {0}", "Аккаунт: {0}"),
    ("Block {0} by IP country", "Блокировать {0} по стране IP"),
    ("{0} Settings", "Настройки {0}"),
    ("What {0} can do in Flux", "Что {0} умеет в Flux"),
    // --- Agent schema fields (Claude & Gemini) ---
    (
        "Show subscription limits in status bar",
        "Показывать лимиты подписки в строке состояния",
    ),
    (
        "Tell Claude about new problems after edits",
        "Сообщать Claude о новых проблемах после правок",
    ),
    (
        "Answer ! shell commands automatically",
        "Автоматически отвечать на вывод команд !",
    ),
    (
        "Run commands in terminal sandbox",
        "Запускать команды в песочнице терминала",
    ),
    (
        "Passes --sandbox to agy acp.",
        "Передаёт --sandbox в agy acp.",
    ),
    ("Disable telemetry", "Отключить телеметрию"),
    (
        "Passes --disable-telemetry to agy acp.",
        "Передаёт --disable-telemetry в agy acp.",
    ),
    ("Skip permission prompts", "Пропускать запросы разрешений"),
    (
        "Passes --dangerously-skip-permissions to agy acp.",
        "Передаёт --dangerously-skip-permissions в agy acp.",
    ),
    // --- Welcome guide: Agents slide, Tour, Finish ---
    ("Sign in to {0} · {1}", "Вход в {0} · {1}"),
    ("Install {0} · {1}", "Установка {0} · {1}"),
    ("Discuss task with {0}", "Обсудить задачу с {0}"),
    (
        "No agent connected yet — you can connect one now or later in Settings → Agents.",
        "Агент пока не подключён — подключите его сейчас или позже в Настройках → Агенты.",
    ),
    ("Setup · Agents", "Настройка · Агенты"),
    (
        "Connect an agent for coding",
        "Подключите агента для работы с кодом",
    ),
    (
        "Flux works with local coding agents using your subscription or key. You can connect several and switch anytime — the default agent's name appears on editor and plugin buttons.",
        "Flux работает с локальными агентами по вашей подписке или ключу. Подключите несколько агентов и переключайтесь между ними. Имя основного агента появится на кнопках в редакторе и плагинах.",
    ),
    ("Needs setup", "Нужна настройка"),
    ("Account: not signed in", "Аккаунт: вход не выполнен"),
    (
        "Install in terminal, then sign in",
        "Установите в терминале, затем войдите",
    ),
    ("Account: —", "Аккаунт: —"),
    ("Switch account", "Сменить аккаунт"),
    ("Sign in in terminal", "Войти в терминале"),
    ("Install in terminal", "Установить в терминале"),
    (
        "Interface buttons will show:",
        "На кнопках интерфейса будет:",
    ),
    ("Found: {0}", "Найден: {0}"),
    ("Reply with {0}", "Ответить с {0}"),
    ("Agents Beside Your Code", "Агенты рядом с кодом"),
    ("Fix with Agent", "Исправить с агентом"),
    (
        "Open a project folder — Flux finds its git, languages and agent sessions by itself. The guide is always at hand: Help → Welcome Guide, or {0}.",
        "Откройте папку проекта — Flux сам найдёт в ней git, языки и сессии агентов. Гайд всегда под рукой: Справка → Гайд по Flux или {0}.",
    ),
    // --- Plugin API 0.7 & multi-agent permissions / settings ---
    ("an agent", "агентом"),
    ("Default ({0})", "Основной ({0})"),
    (
        "Open agent sessions with its own requests",
        "Открывать сессии агентов со своими запросами",
    ),
    (
        "Read and write in every agent session and answer requests for you",
        "Читать и писать во все сессии агентов и отвечать на запросы за вас",
    ),
    (
        "Add to the sessions in the Agents console: {0}",
        "Добавлять к сессиям в пульте агентов: {0}",
    ),
    ("Give agents tools: {0}", "Давать агентам инструменты: {0}"),
    (
        "Give agents tools that ask you before acting: {0}",
        "Давать агентам инструменты, которые спрашивают перед действием: {0}",
    ),
    // --- ChatGPT (Codex CLI) settings, modes, auth and image generation ---
    ("Sandbox mode", "Режим песочницы"),
    (
        "Bypass permissions grants full access.",
        "В режиме «Без разрешений» действуют полные права доступа к диску и сети.",
    ),
    ("Read only", "Только чтение"),
    ("Workspace write", "Запись в проект"),
    ("Full access", "Полный доступ"),
    ("Approval policy", "Политика одобрений"),
    (
        "When Codex asks before running commands or editing files.",
        "Когда Codex спрашивает перед запуском команд и правкой файлов.",
    ),
    (
        "Ask for untrusted actions",
        "Спрашивать для ненадёжных действий",
    ),
    ("On request", "По запросу"),
    ("Never ask", "Не спрашивать"),
    ("Allow image generation", "Разрешить генерацию изображений"),
    (
        "Lets ChatGPT generate images inside the chat.",
        "Позволяет ChatGPT создавать изображения прямо в чате.",
    ),
    (
        "Ask before edits and commands according to your approval policy.",
        "Спрашивать перед правками и командами согласно политике одобрений.",
    ),
    (
        "Approve file edits in the workspace without asking.",
        "Одобрять правки файлов в проекте без подтверждения.",
    ),
    (
        "Read-only planning before executing changes.",
        "Планирование только для чтения перед внесением изменений.",
    ),
    (
        "Allow full disk and network access without asking for approval.",
        "Разрешать полный доступ к диску и сети без подтверждения.",
    ),
    ("OpenAI API Key", "Ключ API OpenAI"),
    (
        "Sign in with your ChatGPT account (codex login).",
        "Вход через аккаунт ChatGPT (codex login).",
    ),
    (
        "Authenticate using OPENAI_API_KEY or codex login --with-api-key.",
        "Авторизация через OPENAI_API_KEY или codex login --with-api-key.",
    ),
    (
        "Image data unavailable (remote file reference).",
        "Агент вернул ссылку без данных изображения.",
    ),
    ("Generating…", "Рисую…"),
    ("Generating image…", "Создаю изображение…"),
];

pub(super) const PLURALS: &[(&str, [&str; 3])] = &[
    (
        "{n} changed file",
        [
            "{n} изменённый файл",
            "{n} изменённых файла",
            "{n} изменённых файлов",
        ],
    ),
    (
        "{n} new LSP error",
        [
            "{n} новая ошибка LSP",
            "{n} новые ошибки LSP",
            "{n} новых ошибок LSP",
        ],
    ),
    (
        "{n} agent available",
        [
            "{n} агент доступен",
            "{n} агента доступны",
            "{n} агентов доступны",
        ],
    ),
    (
        "{n} background process started from Flux is still running. Until it ends, the Dock shows Flux as open.",
        [
            "{n} фоновый процесс, запущенный из Flux, ещё работает. Пока он не завершится, Flux останется открытым в Dock.",
            "{n} фоновых процесса, запущенных из Flux, ещё работают. Пока они не завершатся, Flux останется открытым в Dock.",
            "{n} фоновых процессов, запущенных из Flux, ещё работают. Пока они не завершатся, Flux останется открытым в Dock.",
        ],
    ),
];
