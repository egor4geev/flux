<div align="center">

<img src="docs/images/icon.png" width="88" alt="Flux">

# Flux

**Редактор кода, в котором несколько ИИ-агентов работают параллельно с вами.**

Пока вы пишете новую функцию, Claude выясняет, почему упал тест, а Gemini проверяет последний коммит.

**[Скачать для macOS и Windows](https://github.com/egor4geev/flux/releases/latest)** · [Как установить](#установка) · [English](README.en.md)

[![Последний релиз](https://img.shields.io/github/v/release/egor4geev/flux?label=релиз&color=8590ff)](https://github.com/egor4geev/flux/releases/latest)
[![Лицензия MIT](https://img.shields.io/badge/MIT-4fd18b)](LICENSE)

</div>

![Пульт агентов слева показывает ход четырёх задач. Справа видны правки Claude в коде и кнопка отката.](docs/images/hero.png)

## Закройте вкладку. Агент продолжит работу.

В **Пульте агентов** видно, кто ещё работает, кто закончил и кому нужен ваш ответ. Ответить агенту и проверить остаток лимита можно прямо там.

Flux группирует изменения по сессиям. Откройте правки Claude, сравните их со своим кодом и выберите, какие строки попадут в коммит. Запустить тесты можно тут же, во встроенном терминале.

**Попробуйте на своём проекте.** Подключите Claude или Gemini в разделе **Настройки → Агенты**, откройте проект и отправьте в чат такой запрос.

> Посмотри последний коммит. Что он мог сломать? Найди тесты, которые это проверяют, и скажи, чего в них не хватает. Пока ничего не меняй.

В [бете 0.9.0](https://github.com/egor4geev/flux/releases) можно подключить и **ChatGPT** через Codex CLI, поручать ему задачи и создавать изображения прямо в чате. Чтобы попробовать, выберите канал **Бета** в разделе **Настройки → Обновления**.

## Опишите рутину словами. Flux соберёт из неё сценарий.

> Когда меня упомянут в Telegram, подготовь короткий ответ. Перед отправкой покажи мне черновик.

Агент уточнит детали и соберёт сценарий из блоков. Вы можете поменять любой шаг и проверить сценарий без отправки сообщений.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/flows-dark.png">
    <source media="(prefers-color-scheme: light)" srcset="docs/images/flows-light.png">
    <img src="docs/images/flows-dark.png" alt="Сценарий в Flux от упоминания в Telegram до подготовки, одобрения и отправки ответа" width="100%">
  </picture>
</p>

Подключите **FluxGram** для работы с Telegram и **Flux Remote**, чтобы править и одобрять ответы с телефона. Через своего Telegram-бота можно продолжить разговор с агентом, начатый в редакторе.

Так же можно автоматизировать работу с кодом. Например, когда вам назначат задачу в **Яндекс Трекере**, агент изучит её, подготовит исправление в отдельной копии проекта и запустит тесты. Вы в это время можете работать в своей ветке.

Эти плагины, а также языки и темы доступны в [каталоге Flux](https://github.com/egor4geev/flux-plugins). Для своего сервиса можно [написать плагин](docs/plugins.md).

## Установка

[Скачайте последнюю версию Flux](https://github.com/egor4geev/flux/releases/latest). При первом запуске Flux поможет выбрать язык и тему, а также подключить агентов. Обновления приходят автоматически.

<details>
<summary><strong>macOS 12 и новее</strong> · Apple Silicon и Intel</summary>

Скачайте файл `.dmg` с пометкой `macos-aarch64` для Apple Silicon или `macos-x86_64` для Intel. Перетащите Flux в «Программы».

Если macOS покажет предупреждение при первом запуске сборки из официального релиза, закройте его. Откройте **Системные настройки → Конфиденциальность и безопасность**, нажмите **«Всё равно открыть»** и подтвердите действие паролем или Touch ID.

</details>

<details>
<summary><strong>Windows 10 и 11</strong> · x64 и ARM64</summary>

Скачайте установщик `windows-x86_64-setup.exe` для большинства компьютеров или `windows-aarch64-setup.exe` для ARM. Права администратора не нужны. Для запуска без установки есть портативный `.zip`.

Если SmartScreen покажет предупреждение, убедитесь, что скачали установщик из официального релиза Flux, и выберите **«Подробнее» → «Выполнить в любом случае»**.

</details>

<details>
<summary>Сборка из исходников</summary>

Для сборки на macOS понадобятся [Rust](https://rustup.rs), [CMake](https://cmake.org) и Xcode Command Line Tools.

```sh
git clone https://github.com/egor4geev/flux.git
cd flux
rustup target add wasm32-wasip2
scripts/bundle-macos.sh
open target/release/Flux.app
```

Для сборки под Windows на Mac выполните `rustup target add x86_64-pc-windows-gnu`, `brew install mingw-w64` и `scripts/bundle-windows.sh`.

</details>

## Что бы вы поручили Flux?

[Расскажите о своей задаче](https://github.com/egor4geev/flux/discussions) — особенно если вам приходится решать её каждый день. А если Flux уже экономит вам время, поставьте звезду на GitHub. Так о проекте узнают другие разработчики.

[Сообщить об ошибке](https://github.com/egor4geev/flux/issues/new/choose) · [Помочь проекту](CONTRIBUTING.md) · [Сообщить об уязвимости](SECURITY.md) · [MIT](LICENSE)
