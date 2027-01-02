//! Release 0.10.0: Settings → Agents, the pages of the agents, Plugins and their pages (part 3V).

pub(super) const STRINGS: &[(&str, &str)] = &[
    ("Custom OpenAI API", "Собственный API OpenAI"),
    ("OpenAI API base URL", "Базовый URL API OpenAI"),
    ("Custom API model ID", "Идентификатор модели API"),
    ("OpenAI API key", "Ключ API OpenAI"),
    ("Leave blank to use the existing Codex sign-in. Only Responses-compatible APIs are supported.", "Оставьте пустым для обычного входа Codex. Поддерживаются только API, совместимые с Responses."),
    ("Enter the exact model identifier offered by your gateway.", "Введите точный идентификатор модели вашего шлюза."),
    ("Stored securely for this endpoint. New sessions pick up changes.", "Хранится безопасно для этого адреса. Изменения вступают в силу в новых сессиях."),
    ("Use an HTTPS API base URL or a local HTTP endpoint, without credentials or query parameters.", "Укажите базовый URL HTTPS или локальный HTTP-адрес без учётных данных и параметров запроса."),
    ("Could not save API key", "Не удалось сохранить ключ API"),
    ("The secure credential store is unavailable. Please try again.", "Защищённое хранилище недоступно. Повторите попытку."),
    // All agents.
    (
        "Connected agents and shared rules.",
        "Подключённые агенты и общие правила.",
    ),
    ("Your default", "Основной"),
    ("Turned off", "Выключен"),
    (
        "main primary provider",
        "главный по умолчанию провайдер main default",
    ),
    ("context mention", "контекст упоминание чип context"),
    ("chats startup", "чаты вкладки запуск startup"),
    (
        "terminal exclamation mark",
        "терминал восклицательный знак bash terminal",
    ),
    ("branch working copy", "ветка рабочая копия branch git"),
    ("Answers", "Ответ"),
    ("Type the answer out", "Плавная печать ответа"),
    (
        "The text appears letter by letter. Off, it shows as it arrives.",
        "Текст появляется побуквенно. Выключено — сразу по мере получения.",
    ),
    (
        "animation speed smooth",
        "анимация скорость плавность typing animation",
    ),
    ("Typing speed", "Скорость печати"),
    (
        "It can also be changed under an answer that is typing.",
        "Её же можно сменить под печатающимся ответом.",
    ),
    ("pace fast slow", "темп быстро медленно speed typing"),
    // How an agent is.
    ("Agent connected", "Подключён"),
    ("Stopped by the country check", "Остановлен: страна"),
    ("No connection", "Нет сети"),
    ("Limit used up", "Лимит исчерпан"),
    ("Connection", "Подключение"),
    ("State", "Состояние"),
    ("{0} is on", "{0} включён"),
    (
        "An agent that is off isn't offered in new chats and on buttons.",
        "Выключенный агент не показывается в новых чатах и на кнопках.",
    ),
    ("turn off disable", "выключить отключить enable disable"),
    (
        "{0} runs its commands in Git Bash. Install Git for Windows and check again.",
        "{0} выполняет команды в Git Bash. Установите Git for Windows и проверьте снова.",
    ),
    (
        "Update the program or check the path to it.",
        "Обновите программу или проверьте путь к файлу.",
    ),
    (
        "{0} is stopped by the country check",
        "{0} остановлен проверкой страны",
    ),
    (
        "The IP address is now in {0}. Change the network, the proxy or the list of countries below.",
        "IP-адрес сейчас в стране «{0}». Измените сеть, прокси или список стран ниже.",
    ),
    (
        "The country of the IP address couldn't be found out, so nothing new is sent. The last known data are shown.",
        "Не удалось узнать страну IP-адреса, поэтому новые запросы не уходят. Показаны последние известные данные.",
    ),
    (
        "The subscription's limit is used up",
        "Лимит подписки исчерпан",
    ),
    (
        "It resets {0}. Until then you can work with another agent.",
        "Он обновится {0}. До этого можно работать с другим агентом.",
    ),
    ("Other Agents", "Другие агенты"),
    (
        "Flux types the sign-in command into the terminal and waits until you are signed in.",
        "Flux впишет в терминал команду входа и дождётся его.",
    ),
    (
        "Sign in with its own program, then check it here.",
        "Войдите в его программе, затем проверьте здесь.",
    ),
    (
        "The command opens in the project's terminal. Flux checks the agent itself after that.",
        "Команда откроется в терминале проекта. После установки Flux проверит агента сам.",
    ),
    (
        "Sign in to another account in the terminal",
        "Войти в другой аккаунт в терминале",
    ),
    (
        "Empty — {0} is looked for in PATH.",
        "Пусто — искать {0} в PATH.",
    ),
    (
        "path cli file binary",
        "путь файл программа cli path binary",
    ),
    // The limits.
    ("5 hours", "5 часов"),
    ("Week", "Неделя"),
    ("Resets {0}", "Обновится {0}"),
    ("{0} doesn't tell its limits.", "{0} не сообщает лимиты."),
    (
        "Nothing is known yet: the limits come with the first answer.",
        "Пока ничего не известно: лимиты придут с первым ответом.",
    ),
    // New sessions.
    ("New sessions", "Новые сессии"),
    ("{0} tells the list.", "Список сообщает {0}."),
    (
        "How much the model reasons before it answers.",
        "Сколько модель рассуждает перед ответом.",
    ),
    (
        "thinking reasoning",
        "размышление рассуждение мышление thinking reasoning",
    ),
    (
        "Each chat can have a mode of its own.",
        "В каждом чате режим можно сменить отдельно.",
    ),
    (
        "mode permissions allow bypass",
        "режим разрешения разрешить без подтверждений permissions mode bypass",
    ),
    (
        "Bypass permissions in new chats?",
        "Включить «Без разрешений» в новых чатах?",
    ),
    (
        "{0} will edit files and run commands without asking in every new chat.",
        "{0} сможет менять файлы и выполнять команды без подтверждений в каждом новом чате.",
    ),
    // The country and the proxy.
    (
        "region geolocation vpn",
        "регион россия геолокация vpn region country",
    ),
    ("Proxy", "Прокси"),
    ("Own", "Свой"),
    (
        "Applies to both the agent's process and its country check.",
        "Действует и на процесс агента, и на его проверку страны.",
    ),
    ("Proxy address", "Адрес прокси"),
    ("proxy network vpn", "прокси сеть vpn proxy network"),
    // Only of one agent.
    (
        "Given to {0} when it starts, separated by spaces.",
        "Передаются {0} при запуске, через пробел.",
    ),
    (
        "flags command line",
        "флаги командная строка flags arguments",
    ),
    // What the search finds.
    ("Account and sign-in", "Аккаунт и вход"),
    (
        "Who is signed in to {0}, and its program",
        "Кто вошёл в {0} и какая программа отвечает",
    ),
    (
        "log in out login subscription plan",
        "войти выйти тариф подписка почта login account",
    ),
    ("Subscription limits", "Лимиты подписки"),
    ("5 hours and a week", "5 часов и неделя"),
    ("usage left quota", "расход остаток квота usage limits"),
    ("Country of the IP address", "Страна IP-адреса"),
    (
        "Where the network is now, and whether {0} may work",
        "Где сейчас сеть и может ли работать {0}",
    ),
    // Plugins: the list, the catalog, the card.
    ("All Plugins", "Все плагины"),
    ("Repository", "Репозиторий"),
    ("Search the installed", "Поиск по установленным"),
    ("Search the catalog", "Поиск в каталоге"),
    ("{0} is available", "Доступна {0}"),
    ("In use", "Применена"),
    ("The plugin has stopped", "Плагин остановился"),
    (
        "Try another word or another category.",
        "Попробуйте другое слово или категорию.",
    ),
    (
        "Take one from the catalog, or install it from a folder or an archive.",
        "Возьмите плагин в каталоге или установите из папки или архива.",
    ),
    ("Plugin updates at start", "Обновления плагинов при запуске"),
    (
        "Flux looks for new versions in the catalog when it starts.",
        "Flux проверяет новые версии в каталоге при запуске.",
    ),
    (
        "check for updates automatically",
        "проверять новые версии автоматически check updates",
    ),
    ("A folder or an archive", "Папка или архив"),
    (
        "install file developer",
        "установка установить файл разработка install",
    ),
    ("Plugin catalog", "Каталог плагинов"),
    (
        "Languages, themes, icons and tools",
        "Языки, темы, значки и инструменты",
    ),
    (
        "install marketplace store",
        "установить магазин маркетплейс расширения install marketplace",
    ),
    ("Installed plugin", "Установлен"),
    ("plugin extension", "плагин расширение plugin"),
];

pub(super) const PLURALS: &[(&str, [&str; 3])] = &[];
