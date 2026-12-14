# TV_MAXXING

**English** · [Español](README.es.md) · [Русский](README.ru.md)

Open-source tools to make a Sony BRAVIA Android TV clean, fast and good-looking
(work in progress, see [PLAN.md](PLAN.md), in Spanish):

- **`bravia-maxx`**: a command-line tool that finds the TV, reversibly disables tracking, ads and
  useless apps, and undoes everything if needed. In English, Spanish and Russian.
- **Maxx Launcher**: a lightweight home screen with an Apple TV-like look.
- **Agent skill** (planned for v0.3): instructions so an AI assistant can guide you through the process.

Until `bravia-maxx` is finished, the scripts in `tools/bravia/` do the basic cleanup.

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
3. On the computer, with `adb` installed:

```bash
./tools/bravia/debloat.sh <tv-ip>
```

Accept the "Allow USB debugging" prompt on the TV. To undo everything:

```bash
./tools/bravia/restore.sh <tv-ip>
```

> The list includes the Google launcher. Install another launcher first (for example the one in
> this repo, or Projectivy) or remove that line from `disabled-packages.txt`.

## Find your TV

```bash
cd cli && cargo run --release -- scan            # language from the system
cargo run --release -- scan --lang ru            # or choose: en, es, ru
cargo run --release -- doctor                    # report of the TV; changes nothing
cargo run --release -- apps                      # apps of the profile and their state
cargo run --release -- debloat --dry-run         # what would be disabled, and why
```

`doctor` connects over ADB by itself: you don't need to install `adb`. The first time, it asks you
to confirm the TV, and the TV asks to allow this computer; tick "Always allow from this computer".
