//! The welcome guide's setup (part 10.7): the look (themes, the window's look, the scale) and the
//! languages (the catalog's plugins, the ones found on this Mac, their installs).

pub(super) const STRINGS: &[(&str, &str)] = &[
    // The look.
    ("Catalog", "Каталог"),
    // The languages.
    ("What Do You Write In?", "На чём вы пишете?"),
    (
        "The languages found on this Mac are checked. Flux installs their plugins from the catalog; a language server comes by itself when you open the first file.",
        "Отмечены языки, которые нашлись на этом Mac. Flux поставит их плагины из каталога, а языковой сервер скачает сам, когда вы откроете первый файл.",
    ),
    (
        "The languages found on this computer are checked. Flux installs their plugins from the catalog; a language server comes by itself when you open the first file.",
        "Отмечены языки, которые нашлись на этом компьютере. Flux поставит их плагины из каталога, а языковой сервер скачает сам, когда вы откроете первый файл.",
    ),
    ("Already installed", "Уже установлен"),
    ("Ready to use", "Готов к работе"),
    ("Couldn't install", "Не установился"),
    ("Found on this Mac", "Найден на этом Mac"),
    ("Found on this computer", "Найден на этом компьютере"),
    ("In every project", "Есть в каждом проекте"),
    (
        "Highlighting, errors, completion",
        "Подсветка, ошибки, подсказки",
    ),
    ("Highlighting", "Подсветка"),
    ("JavaScript · TypeScript", "JavaScript · TypeScript"),
    ("C · C++", "C · C++"),
    ("Come with Flux", "Встроены во Flux"),
    (
        "Themes, file icons and tools are in the Marketplace: Settings → Plugins.",
        "Темы, значки файлов и инструменты — в Маркетплейсе: Настройки → Плагины.",
    ),
    ("How Flux Will Look", "Каким будет Flux"),
    (
        "Everything changes at once. Later it is in Settings, in Appearance and Interface.",
        "Всё меняется сразу. Позже — Настройки → Оформление и Интерфейс.",
    ),
    ("What to Start With?", "С чего начать работу?"),
    (
        "Choose what opens when you enter a project. Files and chats always stay at hand, in tabs.",
        "Выберите, что открывать при входе в проект. Файлы и чаты всегда под рукой, во вкладках.",
    ),
    (
        "A chat in the middle, the console with chats and folders on the left",
        "В центре чат, слева Пульт с чатами и папками",
    ),
    (
        "The project tree on the left, a file in the middle",
        "Слева дерево проекта, в центре файл",
    ),
    (
        "The console opens by the button “Agents” on the strip with the tools.",
        "Пульт открывается кнопкой «Агенты» на полосе инструментов.",
    ),
    ("The Catalog Can’t Be Reached", "Каталог недоступен"),
    (
        "Languages can be installed later: Settings → Plugins.",
        "Языки можно поставить позже: Настройки → Плагины.",
    ),
];

pub(super) const PLURALS: &[(&str, [&str; 3])] = &[(
    "Install {n} and Continue",
    [
        "Установить {n} и продолжить",
        "Установить {n} и продолжить",
        "Установить {n} и продолжить",
    ],
)];
