//! Release 0.10.0: the settings of the look, the landscapes and the panels (part 1B).

pub(super) const STRINGS: &[(&str, &str)] = &[
    (
        "The look of the window, its sizes and fonts. Everything changes at once, in every window.",
        "Вид окна, размеры и шрифты. Всё меняется сразу, во всех окнах.",
    ),
    ("Size", "Размер"),
    ("Row density", "Плотность строк"),
    (
        "How tall the rows of lists, the tree and the editor are.",
        "Высота строк в списках, дереве и редакторе.",
    ),
    ("Spacious", "Просторно"),
    ("Compact", "Компактно"),
    ("Icon size", "Размер значков"),
    (
        "The icons of the tool strips. The buttons stay large enough to click.",
        "Значки на панелях инструментов. Область нажатия остаётся удобной.",
    ),
    ("Fonts", "Шрифты"),
    ("Code font", "Шрифт кода"),
    (
        "The editor, the diffs and the terminal.",
        "Редактор, диффы и терминал.",
    ),
    ("Auto · {0}", "Авто · {0}"),
    ("{0} — not installed", "{0} — не установлен"),
    ("Code size", "Размер кода"),
    (
        "“Auto” fits the size to the row density.",
        "«Авто» подбирает размер под плотность строк.",
    ),
    ("Landscape", "Пейзаж"),
    ("Scene", "Рисунок"),
    (
        "The picture on the start page, in a new chat, an empty editor and What’s New.",
        "На старте, в новом чате, пустом редакторе и «Что нового».",
    ),
    ("Alps", "Альпы"),
    ("Fjords", "Фьорды"),
    ("Conifer forest", "Хвойный лес"),
    ("Fuji", "Фудзи"),
    ("Kamchatka", "Камчатка"),
    ("No picture", "Без фона"),
    ("Time of day", "Время суток"),
    (
        "On “Auto”, the landscape follows the clock of this computer.",
        "В режиме «Авто» пейзаж меняется по местным часам.",
    ),
    ("Morning", "Утро"),
    ("Day", "День"),
    ("Evening", "Вечер"),
    ("Night", "Ночь"),
    ("Birds and drifting layers", "Движение птиц и панорамы"),
    (
        "Off — the picture stays, but nothing moves.",
        "Выключено — рисунок остаётся, но не движется.",
    ),
    (
        "Motion is reduced in the system’s settings: the picture stays still.",
        "В настройках системы движение уменьшено: рисунок неподвижен.",
    ),
    (
        "Animations are off: the picture stays still.",
        "Анимации выключены: рисунок неподвижен.",
    ),
    ("When a project opens", "При открытии проекта"),
    ("Start with", "Начинать с"),
    (
        "What opens in the middle when you enter a project.",
        "Что открывается в центре при входе в проект.",
    ),
    (
        "Show the agents’ console on the left",
        "Показывать Пульт агентов слева",
    ),
    (
        "The list of chats and folders beside the conversation.",
        "Список чатов и папок рядом с разговором.",
    ),
];

pub(super) const PLURALS: &[(&str, [&str; 3])] = &[];
