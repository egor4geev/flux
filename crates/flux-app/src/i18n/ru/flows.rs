//! Russian translations for Automations / Flux Flows (ADR-045, Part 2).

pub(super) const STRINGS: &[(&str, &str)] = &[
    // --- General, Launchpad, Notifications, Permissions ---
    ("Automations", "Автоматизации"),
    (
        "Inspect and control automations, approve drafts, and stop all flows",
        "Просматривать и управлять автоматизациями, одобрять черновики и останавливать все сценарии",
    ),
    ("Stop All", "Остановить все"),
    ("Resume All", "Возобновить все"),
    ("All stopped", "Всё остановлено"),
    ("Idle", "Ожидание"),
    (
        "Stop All is active: new triggers are ignored and queued runs are paused.",
        "«Остановить все» активно: новые события игнорируются, а очередь на паузе.",
    ),
    // --- Templates & Sidebar ---
    ("New flow from template", "Новый сценарий из шаблона"),
    ("Flows", "Сценарии"),
    ("Telegram Responder", "Ответчик Telegram"),
    (
        "Reply in {{trigger.chat_title}}",
        "Ответ в {{trigger.chat_title}}",
    ),
    (
        "Comment on {{trigger.key}}",
        "Комментарий к {{trigger.key}}",
    ),
    ("Yandex Tracker", "Яндекс Трекер"),
    ("Plugin", "Плагин"),
    (
        "Draft replies to Telegram mentions or direct messages with your approval",
        "Готовит черновики ответов на упоминания и личные сообщения в Telegram с вашим одобрением",
    ),
    (
        "Reads an incoming Telegram message and drafts a concise reply for approval.",
        "Читает входящее сообщение в Telegram и готовит краткий черновик ответа на одобрение.",
    ),
    ("Tracker Summon", "Призыв в Трекере"),
    (
        "Analyze Yandex Tracker summons and draft a comment with your approval",
        "Разбирает призывы в Яндекс Трекере и готовит черновик комментария с вашим одобрением",
    ),
    (
        "Inspects a Yandex Tracker task when you are summoned and drafts a comment for approval.",
        "Изучает задачу в Яндекс Трекере при призыве и готовит черновик комментария на одобрение.",
    ),
    (
        "No flows yet. Pick a template above to get started.",
        "Сценариев пока нет. Выберите шаблон выше, чтобы начать.",
    ),
    ("5-hour agent quotas", "Лимиты агентов (5 ч)"),
    (
        "No agents enabled in Settings.",
        "В настройках не включён ни один агент.",
    ),
    ("No data yet", "Пока нет данных"),
    // --- Template node titles & descriptions ---
    ("Telegram Trigger", "Триггер Telegram"),
    (
        "Fires when someone mentions you or writes a message",
        "Срабатывает при упоминании или входящем сообщении",
    ),
    ("Tracker Trigger", "Триггер Трекера"),
    (
        "Fires when you are summoned or assigned on a task",
        "Срабатывает при призыве или назначении задачи",
    ),
    ("Anti-loop & Quiet Hours", "Защита от циклов и тихие часы"),
    (
        "Limits reply frequency and pauses during quiet hours",
        "Ограничивает частоту ответов и ставит паузу в тихие часы",
    ),
    (
        "Limits automated replies per task",
        "Ограничивает частоту автоответов по задаче",
    ),
    ("Limits and country", "Лимиты и страна"),
    (
        "Picks an available agent while keeping quota in reserve",
        "Выбирает доступного агента, оставляя запас лимита",
    ),
    ("Draft Reply", "Черновик ответа"),
    (
        "Reads the message and composes a helpful draft reply",
        "Читает сообщение и составляет аккуратный черновик ответа",
    ),
    ("Analyze & Draft Comment", "Анализ и черновик комментария"),
    (
        "Analyzes the task and prepares a comment draft",
        "Анализирует задачу и готовит черновик комментария",
    ),
    ("Approve Reply", "Одобрение ответа"),
    (
        "Wait for confirmation in Flux or remote bot before sending",
        "Ждёт подтверждения во Flux или в боте перед отправкой",
    ),
    ("Approve Comment", "Одобрение комментария"),
    (
        "Wait for confirmation before posting to Yandex Tracker",
        "Ждёт подтверждения перед публикацией в Яндекс Трекер",
    ),
    ("Send Telegram Message", "Отправка сообщения в Telegram"),
    (
        "Delivers the approved reply back to the originating chat",
        "Отправляет одобренный ответ обратно в исходный чат",
    ),
    ("Post Tracker Comment", "Комментарий в Трекер"),
    (
        "Adds the approved comment to the originating task",
        "Публикует одобренный комментарий в исходную задачу",
    ),
    ("Triggers & Limits", "Триггеры и лимиты"),
    ("Approval", "Одобрение"),
    // --- Empty state & Editor ---
    (
        "Automate replies and routine checks",
        "Автоматизируйте ответы и рутинные проверки",
    ),
    (
        "Start from a safe read-only template. Every draft waits for your approval until you explicitly enable full autonomy.",
        "Начните с безопасного шаблона только для чтения. Каждый черновик ждёт вашего одобрения, пока вы явно не включите полную автономность.",
    ),
    ("Flow name", "Название сценария"),
    ("Instructions for the agent…", "Инструкции для агента…"),
    (
        "All allowed (comma-separated)",
        "Все разрешены (через запятую)",
    ),
    (
        "Sample message for Dry Run (optional)",
        "Пример сообщения для тестового прогона (необязательно)",
    ),
    ("Global", "Глобальный"),
    ("Dry Run", "Тестовый прогон"),
    ("Dry run aborted.", "Тестовый прогон прерван."),
    ("Run test", "Проверить"),
    (
        "Simulates the flow without sending external messages",
        "Проверяет сценарий без отправки внешних сообщений",
    ),
    ("Delete flow", "Удалить сценарий"),
    ("Delete flow “{0}”?", "Удалить сценарий «{0}»?"),
    (
        "This removes the flow configuration, queued events, and offline digest items.",
        "Будут удалены настройки сценария, очередь событий и записи сводки.",
    ),
    ("Agent: {0}", "Агент: {0}"),
    ("Foreign text", "Чужой текст"),
    // --- Trigger, Guard, Quota, Prompt, Approval sections ---
    ("Trigger", "Триггер"),
    ("Mention", "Упоминание"),
    ("Direct message", "Личное сообщение"),
    ("Any message", "Любое сообщение"),
    ("Summoned", "Призыв в задаче"),
    ("Assigned to me", "Назначено на меня"),
    ("Board updated", "Обновление доски"),
    (
        "Ignore own messages (anti-loop)",
        "Игнорировать свои сообщения (антицикл)",
    ),
    (
        "When paused (limits, country, or quiet hours)",
        "При паузе (лимиты, страна или тихие часы)",
    ),
    ("Queue and run", "Поставить в очередь"),
    ("Wait 30 min, then digest", "Ждать 30 мин, затем в сводку"),
    ("Skip while paused", "Пропускать на паузе"),
    ("Cooldown (sec)", "Пауза между ответами (сек)"),
    ("Max consecutive replies", "Макс. ответов подряд"),
    ("Quiet hours from", "Тихие часы с"),
    ("to", "до"),
    (
        "Only these chats or tasks (optional)",
        "Только эти чаты или задачи (необязательно)",
    ),
    ("Keep 5h quota reserve (%)", "Запас 5-часового лимита (%)"),
    (
        "Keep computer awake while running",
        "Не давать компьютеру засыпать во время работы",
    ),
    ("Agent priority order", "Порядок агентов"),
    ("Agent prompt", "Промпт агента"),
    ("Read-only", "Только чтение"),
    (
        "Placeholders: {{trigger.key}}, {{trigger.summary}}, {{trigger.author}}, {{trigger.comment_text}}",
        "Подстановки: {{trigger.key}}, {{trigger.summary}}, {{trigger.author}}, {{trigger.comment_text}}",
    ),
    (
        "Placeholders: {{trigger.chat_title}}, {{trigger.sender}}, {{trigger.text}}",
        "Подстановки: {{trigger.chat_title}}, {{trigger.sender}}, {{trigger.text}}",
    ),
    ("Approval and action", "Одобрение и действие"),
    ("With approval", "С одобрением"),
    ("Full autonomy", "Полная автономность"),
    ("Confirmed", "Подтверждено"),
    ("Autonomy reset", "Автономность сброшена"),
    (
        "Drafts pause in the Pulse and remote bot until you click Send or Reject.",
        "Черновики ждут в Пульте и боте, пока вы не нажмёте «Отправить» или «Отклонить».",
    ),
    (
        "Replies go directly to the triggering chat or task without a confirmation card.",
        "Ответы уходят сразу в исходный чат или задачу без карточки подтверждения.",
    ),
    (
        "Enable Full Autonomy for this flow?",
        "Включить полную автономность для этого сценария?",
    ),
    (
        "Replies will be sent without asking for confirmation each time. Flux still enforces strict safety rules:",
        "Ответы будут отправляться без подтверждения каждый раз. Flux сохраняет строгие правила безопасности:",
    ),
    (
        "Autonomous replies can only target the exact chat or task that triggered the flow.",
        "Автономные ответы могут уходить только в тот самый чат или задачу, откуда пришло событие.",
    ),
    (
        "Any edit to prompt, trigger, or target settings revokes full autonomy until confirmed again.",
        "Любое изменение промпта, триггера или адресата сбрасывает полную автономность до повторного подтверждения.",
    ),
    (
        "You can stop all automations immediately at any time with “Stop All”.",
        "Остановить все автоматизации можно в любой момент кнопкой «Остановить все».",
    ),
    ("Enable Full Autonomy", "Включить полную автономность"),
    // --- Pulse ("Пульт") ---
    ("Pulse", "Пульт"),
    ("Approvals", "Одобрения"),
    ("Runs", "Прогоны"),
    ("Queue & Digest", "Очередь и сводка"),
    (
        "No drafts awaiting approval.",
        "Нет черновиков, ожидающих одобрения.",
    ),
    ("Draft text", "Текст черновика"),
    ("Reject", "Отклонить"),
    ("No completed runs yet.", "Завершённых прогонов пока нет."),
    ("Chat ↗", "Чат ↗"),
    (
        "Nothing is paused or waiting in the offline digest.",
        "Очередь и сводка «Пока Flux был закрыт» пусты.",
    ),
    ("Paused queue", "Очередь на паузе"),
    ("While Flux was closed", "Пока Flux был закрыт"),
    ("Process", "Разобрать"),
    // --- Run statuses, pause reasons, digest reasons, notifications ---
    ("Waiting approval", "Ждёт одобрения"),
    ("Paused", "На паузе"),
    ("Completed", "Готово"),
    ("Skipped", "Пропущено"),
    ("Rejected", "Отклонено"),
    ("Cancelled", "Отменено"),
    ("Failed", "Ошибка"),
    ("Running…", "Запуск…"),
    ("Quota reserve reached", "Достигнут запас лимита"),
    ("Blocked in {0}", "Заблокировано в {0}"),
    ("Blocked by country check", "Заблокировано проверкой страны"),
    ("Checking country…", "Проверка страны…"),
    ("No ready agent", "Нет готового агента"),
    ("Waiting for power adapter", "Ожидание питания от сети"),
    ("Paused while Mac cools down", "Пауза из-за нагрева"),
    ("Low disk space", "Мало места на диске"),
    (
        "Waiting for an active run to finish",
        "Ожидание завершения текущего прогона",
    ),
    (
        "Another run is active for this target",
        "По этому чату или задаче уже идёт прогон",
    ),
    ("Cooldown active", "Активна пауза между ответами"),
    ("Quiet hours", "Тихие часы"),
    ("Expired during pause", "Устарело во время паузы"),
    ("Queue overflow", "Переполнение очереди"),
    ("Approval expired", "Срок одобрения истёк"),
    ("Interrupted before restart", "Прервано перед перезапуском"),
    ("Approval needed", "Нужно одобрение"),
    (
        "Flow “{0}” drafted a reply awaiting your confirmation.",
        "Сценарий «{0}» подготовил ответ и ждёт подтверждения.",
    ),
    (
        "Automation paused: quota reserve",
        "Автоматизация на паузе: запас лимита",
    ),
    (
        "Waiting for agent quota to reset.",
        "Ожидание обновления лимита агента.",
    ),
    (
        "Flow “{0}” is waiting for agent quota to reset.",
        "Сценарий «{0}» ждёт обновления лимита агента.",
    ),
    (
        "Automation paused: country check",
        "Автоматизация на паузе: проверка страны",
    ),
    (
        "Agents are blocked in the current country.",
        "Агенты заблокированы в текущей стране.",
    ),
    (
        "Flow “{0}” is paused while agents are blocked by the country check.",
        "Сценарий «{0}» на паузе, пока агенты заблокированы проверкой страны.",
    ),
    ("Automation paused", "Автоматизация на паузе"),
    (
        "Flow “{0}” is paused waiting for system resources.",
        "Сценарий «{0}» на паузе в ожидании ресурсов системы.",
    ),
    (
        "New items were added to the “While Flux was closed” digest.",
        "В сводку «Пока Flux был закрыт» добавлены новые события.",
    ),
    (
        "“{0}” was added to the digest for manual review.",
        "«{0}» добавлено в сводку для ручного разбора.",
    ),
    ("All automations stopped", "Все автоматизации остановлены"),
    (
        "Active runs were cancelled and queue draining is paused.",
        "Активные прогоны отменены, разбор очереди остановлен.",
    ),
    ("Automation failed", "Ошибка автоматизации"),
    ("Flow “{0}” failed", "Ошибка в сценарии «{0}»"),
    (
        "This session belongs to an automation and is read-only.",
        "Эта сессия принадлежит автоматизации и открыта только для чтения.",
    ),
    (
        "Full Autonomy requires Flux",
        "Полная автономность включается во Flux",
    ),
    (
        "Flow “{0}” uses Full Autonomy and can only be enabled inside Flux.",
        "Сценарий «{0}» использует полную автономность — его можно включить только во Flux.",
    ),
];

pub(super) const PLURALS: &[(&str, [&str; 3])] = &[
    (
        "{n} running",
        ["{n} в работе", "{n} в работе", "{n} в работе"],
    ),
    (
        "{n} approval",
        ["{n} одобрение", "{n} одобрения", "{n} одобрений"],
    ),
    (
        "{n} paused",
        ["{n} на паузе", "{n} на паузе", "{n} на паузе"],
    ),
];
