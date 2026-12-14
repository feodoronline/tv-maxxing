# TV_MAXXING

[English](https://github.com/feodoronline/tv-maxxing/blob/main/README.md) · [Español](https://github.com/feodoronline/tv-maxxing/blob/main/README.es.md) · **Русский**

Инструменты с открытым исходным кодом, чтобы телевизор Sony BRAVIA на Android TV стал чистым,
быстрым и красивым (в разработке, план — в [PLAN.md](https://github.com/feodoronline/tv-maxxing/blob/main/PLAN.md), на испанском):

- **`bravia-maxx`**: программа командной строки. Находит телевизор, обратимо отключает
  слежку, рекламу и ненужные приложения и при необходимости возвращает всё как было. На английском,
  испанском и русском.
- **Maxx Launcher** (появится в v0.2): светлый и спокойный главный экран для телевизора с тёмной темой, голосовым поиском и множеством настроек.
- **Навык для ИИ-ассистентов** (появится в v0.3): инструкции, по которым ИИ проведёт вас через весь процесс.

> TV_MAXXING не связан с Sony. Название «BRAVIA» указывает только на то, с какими телевизорами он работает.

## Работает с любым ИИ или без него

- `bravia-maxx` — обычная программа: **ИИ для неё не нужен**.
- Вывод `--json` одинаков на всех языках, поэтому его может прочитать любой ассистент или скрипт.
- Навык появится в v0.3 и будет обычным Markdown в открытом формате `SKILL.md`: ему сможет
  следовать Claude, Codex, Gemini, Cursor или любой другой ассистент; его можно будет просто
  вставить в чат.
- Правила для ИИ-агентов, которые работают с этим репозиторием, — в [AGENTS.md](https://github.com/feodoronline/tv-maxxing/blob/main/AGENTS.md).

## Установка

macOS и Linux:

```bash
curl --proto '=https' --tlsv1.2 -LsSf https://github.com/feodoronline/tv-maxxing/releases/latest/download/bravia-maxx-installer.sh | sh
```

Windows (PowerShell):

```powershell
powershell -ExecutionPolicy Bypass -c "irm https://github.com/feodoronline/tv-maxxing/releases/latest/download/bravia-maxx-installer.ps1 | iex"
```

Или скачайте файл для своей системы на странице [Releases](https://github.com/feodoronline/tv-maxxing/releases), или соберите программу
с помощью [Rust](https://rustup.rs): `cargo install --locked --git https://github.com/feodoronline/tv-maxxing bravia-maxx`.
У каждого архива с программой есть контрольная сумма SHA-256 и аттестация GitHub, по которой можно проверить,
что он собран здесь: `gh attestation verify <файл> --repo feodoronline/tv-maxxing`.

## Очистка BRAVIA

1. На телевизоре: Настройки → Настройки устройства → Об устройстве → нажмите 7 раз на *Сборка*.
2. Вернитесь в «Настройки устройства» → «Для разработчиков» → включите *Отладка по USB*.
3. На компьютере:

```bash
bravia-maxx scan        # найти телевизор; язык системы (--lang en, es, ru)
bravia-maxx doctor      # отчёт о телевизоре; ничего не меняет
bravia-maxx debloat     # что будет отключено и почему, затем спросит
bravia-maxx perf        # анимации 0,5x, чтобы меню работали быстрее (сначала спросит)
bravia-maxx restore     # отменяет последнее изменение; --all — все изменения
```

- `bravia-maxx` сам подключается по ADB: устанавливать `adb` не нужно. В первый раз программа
  попросит подтвердить телевизор, а телевизор запросит разрешение для этого компьютера; отметьте
  «Всегда разрешать отладку с этого компьютера».
- Перед любым изменением программа показывает полный список, спрашивает и сохраняет резервную
  копию в `~/.config/bravia-maxx/backups/` (в Windows — `%APPDATA%\bravia-maxx\backups\`). Приложения отключаются, но никогда не удаляются. С
  `--dry-run` она только показывает, что сделала бы.
- `apps` показывает приложения из профиля и их состояние; `perf --measure` измеряет, сколько
  ресурсов главный экран тратит в простое.
- Лаунчер Google отключается только с `--include-caution` и только пока главным экраном служит
  другой лаунчер (например, Projectivy).
