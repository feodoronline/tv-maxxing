# TV_MAXXING: instructions for AI coding agents

These instructions apply to any AI coding agent working on this repository and to human
contributors. Nothing here depends on a particular AI vendor. Codex, Cursor and GitHub Copilot read
this file on their own, and Claude Code reads it through `CLAUDE.md`. Other tools, such as Gemini CLI
(which reads `GEMINI.md`) or Aider (`--read AGENTS.md`), need to be pointed at it.

Read `PLAN.md` first (in Spanish): it defines the pieces (`cli/` in Rust, `launcher/` in Kotlin,
`skill/`), the safety rules and the phases.

## Conventions

- Code and code comments in English. Commits and `PLAN.md` in Spanish.
- **User-facing text in three languages: English, Spanish and Russian.**
  - CLI: every message and help text lives in `cli/src/i18n.rs`. Never hard-code a user-facing
    string elsewhere; add it in all three languages. `--json` output is never translated.
    Error causes from the OS or libraries may stay untranslated, but only shown as a technical
    detail under a translated message.
  - Launcher: Android string resources in `values/`, `values-es/` and `values-ru/`.
  - README: `README.md` (English), `README.es.md`, `README.ru.md`, kept in sync.
  - `docs/`: in English. User guides that end users read will also get `es` and `ru` versions.
- Commit messages: `feat:`, `fix:`, `perf:`, `docs:`, `chore:` prefixes. Never add a
  `Co-Authored-By` line or any other AI attribution.
- Each phase is developed on its own branch and merged into `main` with a fast-forward when done.
- Never commit IPs, ADB keys, signing keys or `local.properties`.
- In `cli/`: `cargo test` and `cargo clippy --all-targets` must pass with no warnings.

## Phase review (required)

When a phase from `PLAN.md` is finished, before merging into `main`:

1. Run tests and clippy.
2. Have an independent reviewer (ideally a stronger model than the one that wrote the code)
   review the phase, with `docs/phase-review.md` as its prompt. Give it the phase id and the git
   range, not your own conclusions. In Claude Code this is the `phase-reviewer` agent
   (`.claude/agents/phase-reviewer.md`, which loads that same file).
3. Verify every finding yourself. Fix the confirmed ones; for each one you discard, say why.
4. Show the user a summary of the review (findings, fixes, discarded) and only then merge.
