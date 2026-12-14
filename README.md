# TV_MAXXING

**English** · [Español](https://github.com/feodoronline/tv-maxxing/blob/main/README.es.md) · [Русский](https://github.com/feodoronline/tv-maxxing/blob/main/README.ru.md)

Open-source tools to make a Sony BRAVIA Android TV clean, fast and good-looking
(work in progress, see [PLAN.md](https://github.com/feodoronline/tv-maxxing/blob/main/PLAN.md), in Spanish):

- **`bravia-maxx`**: a command-line tool that finds the TV, reversibly disables tracking, ads and
  useless apps, and undoes everything if needed. In English, Spanish and Russian.
- **Maxx Launcher** (planned for v0.2): a light, calm home screen for the TV, with a dark theme, voice search and plenty of settings.
- **Agent skill** (planned for v0.3): instructions so an AI assistant can guide you through the process.

> TV_MAXXING is not affiliated with Sony. "BRAVIA" is only used to say which TVs it works with.

## Works with any AI, or none

- `bravia-maxx` is a normal program: **it needs no AI at all**.
- Its `--json` output is the same in every language, so any assistant or script can read it.
- The skill, planned for v0.3, will be plain Markdown in the open `SKILL.md` format: Claude,
  Codex, Gemini, Cursor or any other assistant will be able to follow it, or you can paste it into a chat.
- To work on this repository with an AI coding agent, its rules are in [AGENTS.md](https://github.com/feodoronline/tv-maxxing/blob/main/AGENTS.md).

## Install

macOS and Linux:

```bash
curl --proto '=https' --tlsv1.2 -LsSf https://github.com/feodoronline/tv-maxxing/releases/latest/download/bravia-maxx-installer.sh | sh
```

Windows (PowerShell):

```powershell
powershell -ExecutionPolicy Bypass -c "irm https://github.com/feodoronline/tv-maxxing/releases/latest/download/bravia-maxx-installer.ps1 | iex"
```

Or download the file for your system from [Releases](https://github.com/feodoronline/tv-maxxing/releases), or build it with
[Rust](https://rustup.rs): `cargo install --locked --git https://github.com/feodoronline/tv-maxxing bravia-maxx`.
Every binary archive has a SHA-256 checksum and a GitHub attestation, to check it was built here:
`gh attestation verify <file> --repo feodoronline/tv-maxxing`.

## Clean up a BRAVIA

1. On the TV: Settings → Device Preferences → About → press *Build* 7 times.
2. Go back to Device Preferences → Developer options → turn on *USB debugging*.
3. On the computer:

```bash
bravia-maxx scan        # find the TV; language from the system (--lang en, es, ru)
bravia-maxx doctor      # report of the TV; changes nothing
bravia-maxx debloat     # what it would disable and why, then it asks
bravia-maxx perf        # animations at 0.5x, so menus feel faster (asks first)
bravia-maxx restore     # undoes the last change; --all undoes all of them
```

- `bravia-maxx` connects over ADB by itself: you don't need to install `adb`. The first time, it
  asks you to confirm the TV, and the TV asks to allow this computer; tick "Always allow from this
  computer".
- Before changing anything it shows the full list and asks, and it saves a backup in
  `~/.config/bravia-maxx/backups/` (on Windows, `%APPDATA%\bravia-maxx\backups\`). Apps are disabled, never uninstalled. With `--dry-run` it only
  shows what it would do.
- `apps` lists the apps in the profile and their state; `perf --measure` measures how much the home
  screen uses while idle.
- The Google launcher is only disabled with `--include-caution`, and only while another launcher
  (such as Projectivy) is the home screen.
