pub(super) const STRINGS: &[(&str, &str)] = &[
    (
        "Element and screenshot attached",
        "Элемент и снимок приложены",
    ),
    ("Screenshot attached", "Снимок приложен"),
    ("Open local site…", "Открыть локальный сайт…"),
    ("Reload local preview", "Обновить локальный сайт"),
    ("Local preview", "Локальный сайт"),
    (
        "Enter a loopback address and port",
        "Укажите локальный адрес и порт",
    ),
    (
        "Could not load local HTML",
        "Не удалось открыть локальную страницу",
    ),
    (
        "Only this local port, read-only",
        "Только этот локальный порт, без записи",
    ),
    ("Just once", "Один раз"),
    ("Always", "Всегда"),
    ("Allow once", "Разрешить один раз"),
    ("Allow always", "Разрешить всегда"),
    ("Revoke", "Отозвать"),
    ("Network", "Сеть"),
    ("Board network access", "Доступ доски к сети"),
    ("Board network access ({0})", "Доступ доски к сети ({0})"),
    ("Network access is off", "Доступ к сети закрыт"),
    ("Network request blocked", "Запрос в сеть заблокирован"),
    ("Allowed for this board", "Разрешено для этой доски"),
    ("Allowed for every board", "Разрешено для всех досок"),
    ("Show full URL", "Показать полный URL"),
    ("Hide query parameters", "Скрыть параметры"),
    (
        "Loading approved request…",
        "Выполняется разрешённый запрос…",
    ),
    ("Allow network access?", "Разрешить доступ к сети?"),
    (
        "Always: any address on {0}, for this board only. No cookies.",
        "Всегда — любые адреса {0}, только для этой доски. Без cookie.",
    ),
    (
        "Always: any address on {0}, for every board. No cookies.",
        "Всегда — любые адреса {0}, для всех досок. Без cookie.",
    ),
    // Settings → Boards.
    (
        "A board goes online only with your permission, site by site.",
        "Доска выходит в сеть только с вашего разрешения, отдельно на каждый сайт.",
    ),
    (
        "One list of sites for every board",
        "Один список сайтов на все доски",
    ),
    (
        "A site you always allow on one board opens on the others too.",
        "Сайт, разрешённый навсегда на одной доске, открывается и на остальных.",
    ),
    (
        "The globe on a board shows what that board may open.",
        "Что можно открывать доске, показывает глобус в её заголовке.",
    ),
    ("No sites yet", "Пока ни одного сайта"),
    (
        "A site appears here when you choose “Always” in a board’s question.",
        "Сайт появится здесь, когда вы ответите на вопрос доски «Всегда».",
    ),
    (
        "Last request was blocked: boards allow only public HTTPS GET without custom headers or credentials.",
        "Последний запрос заблокирован: доскам доступен только публичный HTTPS GET без заголовков и cookie.",
    ),
    (
        "Last request did not reach confirmation: use an exact public HTTPS URL without fragments or local addresses.",
        "Последний запрос не дошёл до подтверждения: нужен точный публичный HTTPS-адрес без фрагментов и локальных адресов.",
    ),
    (
        "Last request was skipped: the board sends too many requests.",
        "Последний запрос пропущен: доска отправляет слишком много запросов.",
    ),
    (
        "The approved request could not be completed: a network error, a redirect, a non-2xx status, or a response over 32 KiB.",
        "Не удалось выполнить разрешённый запрос: ошибка сети, перенаправление, статус не 2xx или ответ больше 32 КиБ.",
    ),
    (
        "When this board calls window.fluxFetch(url) or fetch(url) for a public HTTPS GET without headers, the permission prompt appears right here.",
        "Когда эта доска вызовет window.fluxFetch(url) или fetch(url) для публичного HTTPS GET без заголовков, запрос разрешения появится прямо здесь.",
    ),
    ("Close board", "Закрыть доску"),
    (
        "Close “{0}”? The agent’s pending question will be cancelled.",
        "Закрыть «{0}»? Ожидающий вопрос агента будет отменён.",
    ),
    (
        "Close “{0}”? Its pending network request will be declined.",
        "Закрыть «{0}»? Ожидающий запрос в сеть будет отклонён.",
    ),
    (
        "Close “{0}”? Its unsent board notes will be discarded.",
        "Закрыть «{0}»? Неотправленные замечания на доске будут удалены.",
    ),
    (
        "Board requests network access",
        "Доска запрашивает доступ к сети",
    ),
    ("Share data with Flux", "Делиться данными с Flux"),
    ("Usage statistics", "Статистика использования"),
    (
        "Local testing only. Counts feature use and errors without code, messages or file paths.",
        "Только для локальной проверки. Считаем использование функций и ошибки без кода, сообщений и путей к файлам.",
    ),
    // Chat board UI, placement menu, empty state, and dismiss/recall controls (parts 1.3 & 1.6).
    ("Save board", "Сохранить доску"),
    ("Saved in this project", "Сохранена в этом проекте"),
    ("Saved for all projects", "Сохранена для всех проектов"),
    ("This project", "Этот проект"),
    ("Every project", "Все проекты"),
    ("Show board", "Показать доску"),
    ("Board placement and options", "Место и настройки доски"),
    ("Where to keep", "Где держать"),
    ("Next to conversation", "Рядом с разговором"),
    ("Full tab", "На всю вкладку"),
    ("Back to conversation", "Вернуть к разговору"),
    ("Thumbnail in corner", "Миниатюрой в углу"),
    ("Collapse to corner", "Свернуть в угол"),
    ("Hide from screen", "Убрать с экрана"),
    (
        "Agent opens board automatically",
        "Агент открывает доску сам",
    ),
    ("Remove page from board", "Убрать страницу с доски"),
    ("Drag to resize", "Потяните, чтобы увеличить"),
    (
        "Agent hasn’t shown anything yet",
        "Агент ещё ничего не показал",
    ),
    (
        "When the agent has something to show, the board will open automatically.",
        "Когда ему будет что показать, доска откроется сама.",
    ),
    ("Preparing page…", "Страница готовится…"),
    ("{0} is showing", "{0} показывает"),
    ("updated just now", "обновлено сейчас"),
    ("{0} s ago", "{0} с назад"),
    ("{0} min ago", "{0} мин назад"),
    // Board page annotations (part 4.1).
    ("Mark up", "Поправить"),
    (
        "Mark a spot on the page and write what to change",
        "Отметить место на странице и написать, что не так",
    ),
    (
        "Click what needs to change",
        "Нажмите на то, что нужно поправить",
    ),
    ("What should change here?", "Что здесь поправить?"),
    (
        "Add a general note or press Enter to send",
        "Можно дописать общее или сразу отправить",
    ),
    ("From the board · “{0}”", "С доски · «{0}»"),
    (
        "From the board · “{0}” (notes: {1})",
        "С доски · «{0}» (замечаний: {1})",
    ),
    ("Board note · {0} ({1})", "С доски · {0} ({1})"),
    (
        "Switch to ask before edits or plan mode to share local page data.",
        "Чтобы отправить данные страницы, выберите «Спрашивать перед правками» или режим плана.",
    ),
    ("Board element attached", "Приложен элемент доски"),
    (
        "Local preview attached",
        "Приложены данные локальной страницы",
    ),
];
