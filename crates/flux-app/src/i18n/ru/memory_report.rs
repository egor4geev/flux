//! Release 0.9.0: the memory report (`memory_report.rs`) — the text that Copy and Save give —,
//! its page in Settings (`memory_settings.rs`) and the status bar's memory (`memory_status.rs`).

pub(super) const STRINGS: &[(&str, &str)] = &[
    ("Flux memory report", "Отчёт о памяти Flux"),
    ("Uptime: {0}", "Время работы: {0}"),
    ("Open windows: {0}", "Открытые окна: {0}"),
    ("{0}×{1} pt, scale {2}", "{0}×{1} пт, масштаб {2}"),
    ("Screens: {0}", "Экраны: {0}"),
    ("Memory: {0}", "Память: {0}"),
    ("not available on this system", "недоступна в этой системе"),
    ("peak {0}", "пик {0}"),
    ("Committed memory: {0}", "Выделенная память: {0}"),
    ("Video memory: {0}", "Видеопамять: {0}"),
    (
        "Committed memory consists of:",
        "Из чего состоит выделенная память:",
    ),
    // The parts of the memory.
    ("Heap", "Куча"),
    ("Heap in use: {0}", "Занято в куче: {0}"),
    ("{0} in use", "занято {0}"),
    (
        "Syntax trees (tree-sitter)",
        "Деревья подсветки (tree-sitter)",
    ),
    ("Decoded pictures", "Раскодированные картинки"),
    ("The rest", "Остальное"),
    ("Graphics buffers", "Буферы графики"),
    ("Graphics in video memory", "Графика в видеопамяти"),
    (
        "Unlabeled memory (plugins, compiled code)",
        "Память без метки (плагины, скомпилированный код)",
    ),
    ("Thread stacks", "Стеки потоков"),
    (
        "Changed pages of code and libraries",
        "Изменённые страницы кода и библиотек",
    ),
    ("Other", "Прочее"),
    (
        "The parts exceed the total by {0}",
        "Части больше итога на {0}",
    ),
    // The programs Flux started, by who started them.
    (
        "Programs Flux started: {0}, {1}",
        "Программы, запущенные Flux: {0}, {1}",
    ),
    ("Terminal · {0}", "Терминал · {0}"),
    ("Language server · {0}", "Языковой сервер · {0}"),
    ("Other: {0}", "Прочее: {0}"),
    // The plugins.
    (
        "Plugins: {0}, memory {1}, code {2}",
        "Плагины: {0}, память {1}, код {2}",
    ),
    ("{0} (service)", "{0} (служба)"),
    (
        "{0}: memory {1}, peak {2}, code {3}",
        "{0}: память {1}, пик {2}, код {3}",
    ),
    // The grammars.
    (
        "Grammar stores: {0}, about {1} (estimate)",
        "Хранилища грамматик: {0}, около {1} (оценка)",
    ),
    (
        "{0}: tabs {1}, tree nodes {2}, stores of tabs {3}, stores of layers {4}",
        "{0}: вкладок {1}, узлов дерева {2}, хранилищ вкладок {3}, хранилищ слоёв {4}",
    ),
    ("Collected in {0}", "Собран за {0}"),
    // The windows' graphics (part B).
    ("Window graphics: {0}", "Графика окон: {0}"),
    ("Window {0} — {1}: {2}", "Окно {0} — {1}: {2}"),
    ("Frames", "Кадры"),
    ("Paths", "Пути"),
    ("Paths, multisampled", "Пути, мультисэмплинг"),
    ("Glyphs and icons", "Глифы и значки"),
    ("Pictures and emoji", "Картинки и эмодзи"),
    ("Instance buffers", "Буферы примитивов"),
    (
        "Instance buffers of all windows: {0}",
        "Буферы примитивов всех окон: {0}",
    ),
    (
        "Metal has allocated in all: {0} (with the system's own)",
        "Metal выделил всего: {0} (вместе с системой)",
    ),
    // The decoded pictures (part B).
    (
        "Decoded pictures: {0}, {1}",
        "Раскодированные картинки: {0}, {1}",
    ),
    (
        "Plugins' pictures (avatars, photos)",
        "Картинки плагинов (аватары, фото)",
    ),
    (
        "Media playing (videos, stickers)",
        "Играющие медиа (видео, стикеры)",
    ),
    ("Picture viewer", "Просмотр картинок"),
    (
        "Interface pictures (Markdown preview, logos)",
        "Картинки интерфейса (превью Markdown, логотипы)",
    ),
    ("Video viewer", "Просмотр видео"),
    ("Pictures in agents' chats", "Картинки в чатах агентов"),
    // Settings → Memory and Help → Memory Report.
    ("Memory", "Память"),
    ("Memory Report", "Отчёт о памяти"),
    (
        "How much memory Flux takes and what holds it. The numbers refresh every 2 seconds while this page is open.",
        "Сколько памяти занимает Flux и что её держит. Пока раздел открыт, цифры обновляются раз в 2 секунды.",
    ),
    ("Flux now", "Flux сейчас"),
    ("Peak", "Пик"),
    ("Flux and its programs", "Flux с программами"),
    ("Committed", "Выделено"),
    ("Video memory", "Видеопамять"),
    (
        "This system doesn't tell how much memory Flux takes.",
        "Эта система не сообщает, сколько памяти занимает Flux.",
    ),
    (
        "The report as text, with the version and the system — for a bug report",
        "Отчёт текстом, с версией и системой — для сообщения об ошибке",
    ),
    ("Save to File…", "Сохранить в файл…"),
    ("Saved: {0}", "Сохранено: {0}"),
    (
        "Show memory in the status bar",
        "Показывать память в строке состояния",
    ),
    (
        "Flux's memory in every window, updated every 5 seconds. A click opens this report.",
        "Память Flux в каждом окне, обновляется раз в 5 секунд. Щелчок открывает этот отчёт.",
    ),
    ("What it consists of", "Из чего состоит"),
    (
        "What the committed memory consists of",
        "Из чего состоит выделенная память",
    ),
    (
        "The parts were read a moment after the total, so together they are a little more.",
        "Части прочитаны чуть позже итога, поэтому вместе они немного больше.",
    ),
    ("Programs Flux started", "Программы, запущенные Flux"),
    ("No programs are running.", "Запущенных программ нет."),
    ("No plugins are running.", "Работающих плагинов нет."),
    ("Grammars", "Грамматики"),
    ("{0}, about {1}", "{0}, около {1}"),
    ("Tabs", "Вкладки"),
    ("Tree nodes", "Узлы дерева"),
    ("Stores", "Хранилища"),
    (
        "No files with a grammar are open.",
        "Открытых файлов с грамматикой нет.",
    ),
    (
        "A store is a grammar's working memory: each tab has its own, an embedded language adds one. Its size is an estimate.",
        "Хранилище — рабочая память грамматики: у каждой вкладки своё, вставленный язык добавляет ещё одно. Размер — оценка.",
    ),
    ("Windows and Screens", "Окна и экраны"),
    ("Window Graphics", "Графика окон"),
    ("Window {0} · {1}", "Окно {0} · {1}"),
    (
        "Instance buffers of all windows",
        "Буферы примитивов всех окон",
    ),
    (
        "Metal in all, with the system's own",
        "Metal всего, вместе с системой",
    ),
    (
        "While a window draws frame after frame — an animation, scrolling, an agent at work — the graphics driver holds working memory of its own on top of this, and gives it back a few seconds after the last frame.",
        "Пока окно рисует кадр за кадром — анимация, прокрутка, работа агента, — видеодрайвер держит сверх этого свою рабочую память и отдаёт её через несколько секунд после последнего кадра.",
    ),
    ("Decoded Pictures", "Раскодированные картинки"),
    (
        "No pictures are held decoded.",
        "Раскодированных картинок нет.",
    ),
    ("{0}×{1} pt", "{0}×{1} пт"),
    ("Screens", "Экраны"),
    ("Uptime", "Время работы"),
    (
        "Flux's memory now. Click to open the memory report.",
        "Память Flux сейчас. Щелчок открывает отчёт о памяти.",
    ),
];

pub(super) const PLURALS: &[(&str, [&str; 3])] = &[
    (
        "{n} process",
        ["{n} процесс", "{n} процесса", "{n} процессов"],
    ),
    (
        "{n} store",
        ["{n} хранилище", "{n} хранилища", "{n} хранилищ"],
    ),
    (
        "{n} texture",
        ["{n} текстура", "{n} текстуры", "{n} текстур"],
    ),
    (
        "{n} picture",
        ["{n} картинка", "{n} картинки", "{n} картинок"],
    ),
];
