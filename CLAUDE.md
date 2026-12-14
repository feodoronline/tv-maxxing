# TV_MAXXING

Read `PLAN.md` first: it defines the pieces (`cli/` in Rust, `launcher/` in Kotlin, `skill/`),
the safety rules and the phases.

## Conventions

- Code, CLI messages and code comments in English. Commits, `PLAN.md` and `docs/` in Spanish.
- Commit messages: `feat:`, `fix:`, `perf:`, `docs:`, `chore:` prefixes. Never add a
  `Co-Authored-By` line or any other Claude attribution.
- Each phase is developed on its own branch and merged into `main` with a fast-forward when done.
- Never commit IPs, ADB keys, signing keys or `local.properties`.
- In `cli/`: `cargo test` and `cargo clippy --all-targets` must pass with no warnings.

## Phase review (required)

When a phase from `PLAN.md` is finished, before merging into `main`:

1. Run tests and clippy.
2. Launch the `phase-reviewer` agent with the phase id and the git range to review. Give it the
   code and the phase, not your own conclusions.
3. Verify every finding yourself. Fix the confirmed ones; for each one you discard, say why.
4. Show the user a summary of the review (findings, fixes, discarded) and only then merge.
