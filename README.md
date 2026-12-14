# TV_MAXXING

**English** · [Español](README.es.md) · [Русский](README.ru.md)

Open-source tools to make a Sony BRAVIA Android TV clean, fast and good-looking
(work in progress, see [PLAN.md](PLAN.md), in Spanish):

- **`bravia-maxx`**: a command-line tool that finds the TV, reversibly disables tracking, ads and
  useless apps, and undoes everything if needed. In English, Spanish and Russian.
- **Maxx Launcher**: a lightweight home screen with an Apple TV-like look.
- **Agent skill** (planned for v0.3): instructions so an AI assistant can guide you through the process.

> TV_MAXXING is not affiliated with Sony. "BRAVIA" is only used to say which TVs it works with.

## Works with any AI, or none

- `bravia-maxx` is a normal program: **it needs no AI at all**.
- Its `--json` output is the same in every language, so any assistant or script can read it.
- The skill, planned for v0.3, will be plain Markdown in the open `SKILL.md` format: Claude,
  Codex, Gemini, Cursor or any other assistant will be able to follow it, or you can paste it into a chat.
- To work on this repository with an AI coding agent, its rules are in [AGENTS.md](AGENTS.md).

## Clean up a BRAVIA

1. On the TV: Settings → Device Preferences → About → press *Build* 7 times.
2. Go back to Device Preferences → Developer options → turn on *USB debugging*.
3. On the computer, with [Rust](https://rustup.rs) installed (ready-made downloads will come with v0.1):

```bash
cd cli
cargo run --release -- scan        # find the TV; language from the system (--lang en, es, ru)
cargo run --release -- doctor      # report of the TV; changes nothing
cargo run --release -- debloat     # what it would disable and why, then it asks
cargo run --release -- perf        # animations at 0.5x, so menus feel faster (asks first)
cargo run --release -- restore     # undoes the last change; --all undoes all of them
```

- `bravia-maxx` connects over ADB by itself: you don't need to install `adb`. The first time, it
  asks you to confirm the TV, and the TV asks to allow this computer; tick "Always allow from this
  computer".
- Before changing anything it shows the full list and asks, and it saves a backup in
  `~/.config/bravia-maxx/backups/`. Apps are disabled, never uninstalled. With `--dry-run` it only
  shows what it would do.
- `apps` lists the apps in the profile and their state; `perf --measure` measures how much the home
  screen uses while idle.
- The Google launcher is only disabled with `--include-caution`, and only while another launcher
  (such as Projectivy) is the home screen.
