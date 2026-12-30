//! Russian translations for the status in Flux: its block in Settings → System, the item of the status bar
//! (0.12.0-beta.2).

pub(super) const STRINGS: &[(&str, &str)] = &[
    ("Status in Flux", "Статус в Flux"),
    ("Your status in Flux", "Ваш статус в Flux"),
    (
        "The status of a beta tester, by the code from an email",
        "Статус участника бета-теста, по коду из письма",
    ),
    (
        "beta email code founder pioneer resident member account",
        "бета почта код основатель первопроходец резидент участник аккаунт значок",
    ),
    // The roles.
    ("Founder", "Основатель"),
    ("Founder #{0}", "Основатель #{0}"),
    ("Pioneer", "Первопроходец"),
    ("Pioneer #{0}", "Первопроходец #{0}"),
    ("Resident", "Резидент"),
    ("Member", "Участник"),
    // No status yet.
    (
        "Confirm the email you signed up for the beta with: the status will appear here and in the status bar.",
        "Подтвердите почту, с которой записывались на бету: статус появится здесь и в строке состояния.",
    ),
    (
        "Confirm the email once more: the status comes as the server has it now.",
        "Подтвердите почту ещё раз: статус обновится до того, что сейчас на сервере.",
    ),
    ("Email", "Почта"),
    (
        "I have an access code from a friend",
        "Есть код доступа от друга",
    ),
    ("Access code", "Код доступа"),
    ("Get Code", "Получить код"),
    ("Get a code in {0}", "Получить код через {0}"),
    ("Sign up on the site", "Записаться на сайте"),
    (
        "The email goes only to fluxeditor.tech, to send the code. This computer keeps its shortened form.",
        "Почта уходит только на fluxeditor.tech, чтобы отправить код. На этом компьютере хранится её сокращённый вид.",
    ),
    // The code from the email.
    ("An email is on its way to {0}", "Письмо ушло на {0}"),
    (
        "A new email is on its way to {0}",
        "Новое письмо ушло на {0}",
    ),
    (
        "The code from the email is out of date. Send a new one.",
        "Срок действия кода вышел. Отправьте новый.",
    ),
    ("Six digits from the email", "Шесть цифр из письма"),
    ("Send Again", "Отправить ещё раз"),
    ("Send again in {0}", "Отправить ещё раз через {0}"),
    ("Another Email", "Другая почта"),
    // The status.
    ("Confirmed {0}", "Подтверждён {0}"),
    (
        "The first year of Pro is {0} ₽ a month, then {1}% off for good",
        "Первый год Pro — {0} ₽/мес, дальше скидка {1} % навсегда",
    ),
    (
        "The first year of Pro is {0} ₽ a month",
        "Первый год Pro — {0} ₽/мес",
    ),
    ("Refresh Status", "Обновить статус"),
    ("Unlink", "Отвязать"),
    ("Unlink the status?", "Отвязать статус?"),
    (
        "It will leave this computer. The same email brings it back.",
        "Он исчезнет с этого компьютера. Вернуть его можно той же почтой.",
    ),
    // What went wrong.
    (
        "This doesn’t look like an email. Check it, for example name@example.com.",
        "Это не похоже на почту. Проверьте адрес, например name@example.com.",
    ),
    (
        "An access code has only Latin letters, digits and hyphens. Check it.",
        "В коде доступа только латинские буквы, цифры и дефисы. Проверьте его.",
    ),
    (
        "The code is the six digits from the email.",
        "Код — это шесть цифр из письма.",
    ),
    (
        "This email isn’t on the beta list. Sign up on the site, or enter an access code from a friend.",
        "Этой почты нет в списке беты. Запишитесь на сайте или укажите код доступа от друга.",
    ),
    (
        "The code is wrong or out of date. Check the digits or get a new one.",
        "Код не подошёл или устарел. Проверьте цифры или запросите новый.",
    ),
    (
        "Too many tries. Get a new code in a couple of minutes.",
        "Слишком много попыток. Запросите новый код через пару минут.",
    ),
    (
        "Too many emails. A new one can be sent once in two minutes, three times a day at most.",
        "Писем слишком много. Новое можно отправить раз в две минуты и не больше трёх раз в сутки.",
    ),
    (
        "No connection to fluxeditor.tech. Check the network and try again.",
        "Нет связи с fluxeditor.tech. Проверьте сеть и попробуйте снова.",
    ),
    (
        "The server is taking too long to answer. Try again in a minute.",
        "Сервер долго не отвечает. Попробуйте через минуту.",
    ),
    (
        "The server didn’t accept the code. Check the digits or get a new one.",
        "Сервер не принял код. Проверьте цифры или запросите новый.",
    ),
    (
        "The server didn’t accept the email or the access code. Check them.",
        "Сервер не принял почту или код доступа. Проверьте их.",
    ),
    (
        "The server isn’t working right now. Try again later.",
        "Сервер сейчас не работает. Попробуйте позже.",
    ),
    (
        "The server’s answer couldn’t be verified, so nothing has changed. Try again later.",
        "Ответ сервера не прошёл проверку, поэтому ничего не изменилось. Попробуйте позже.",
    ),
    (
        "This status needs a newer Flux. Update it and try again.",
        "Для этого статуса нужна более новая версия Flux. Обновите его и попробуйте снова.",
    ),
    (
        "Couldn’t save the status on this computer. Check the free space.",
        "Не удалось сохранить статус на этом компьютере. Проверьте свободное место.",
    ),
    (
        "Couldn’t remove the status file. Try again.",
        "Не удалось удалить файл статуса. Попробуйте снова.",
    ),
];
